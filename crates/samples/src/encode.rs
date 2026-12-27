//! Ogg Vorbis export (06-format-and-export.md §Ogg Vorbis 导出): decode any
//! importable file, take a frame range, encode with oxivorbis in
//! quality VBR, and publish the file atomically. Control thread only; the
//! output is reproducible (the stream serial comes from the encoded audio).

use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::Path;

use oxitone_core::wire::{EncodeOggVorbisRequest, EncodedAudioInfo, SampleFormat};
use oxitone_core::{codes, version::check_protocol_version, OxitoneError, PROTOCOL_VERSION};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

use crate::inspect::{read_sample, validate_path};
use crate::VorbisWriter;

/// Default quality when the request leaves it out.
pub const DEFAULT_QUALITY: f32 = 0.4;

fn invalid(message: impl Into<String>, path: &str) -> OxitoneError {
    OxitoneError::with_path(codes::INVALID_PROJECT, message, path.to_string())
}

fn encode_failed(error: impl std::fmt::Display, path: &str) -> OxitoneError {
    OxitoneError::with_path(
        codes::ASSET_UNAVAILABLE,
        format!("ogg vorbis encoding failed: {error}"),
        path.to_string(),
    )
}

/// Encode `request.path` (or its `[start_frame, start_frame + frames)`
/// range) to Ogg Vorbis at `request.output`.
pub fn encode_ogg_vorbis(
    request: &EncodeOggVorbisRequest,
) -> Result<EncodedAudioInfo, OxitoneError> {
    check_protocol_version(&request.protocol_version)?;
    validate_path(&request.path, "path")?;
    validate_path(&request.output, "output")?;
    let quality = request.quality.unwrap_or(DEFAULT_QUALITY);
    if !quality.is_finite() || !(-0.2..=1.0).contains(&quality) {
        return Err(invalid("quality must be between -0.2 and 1", "quality"));
    }
    let decoded = read_sample(Path::new(&request.path))?;
    let total = decoded.frames();
    let start = request.start_frame.unwrap_or(0);
    let frames = request.frames.unwrap_or(total.saturating_sub(start));
    if start > total || frames > total - start {
        return Err(invalid(
            format!(
                "frames {start}..{} lie outside the {total} frames of the input",
                u128::from(start) + u128::from(frames)
            ),
            "frames",
        ));
    }
    if frames == 0 {
        return Err(invalid("nothing to encode: the range is empty", "frames"));
    }
    let range = start as usize..(start + frames) as usize;
    let channels: Vec<&[f32]> = decoded
        .channels
        .iter()
        .map(|ch| &ch[range.clone()])
        .collect();
    let rate = decoded.sample_rate;

    // A serial from the audio itself keeps the file reproducible.
    let mut hash = Sha256::new();
    hash.update(decoded.metadata.sha256.as_bytes());
    hash.update(start.to_le_bytes());
    hash.update(frames.to_le_bytes());
    let digest = hash.finalize();
    let serial = u32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]]);
    let sha256 = encode_file(Path::new(&request.output), &channels, rate, quality, serial)
        .map_err(|e| encode_failed(e, &request.output))?;
    Ok(EncodedAudioInfo {
        protocol_version: PROTOCOL_VERSION.into(),
        path: request.output.clone(),
        sha256,
        format: SampleFormat::Ogg,
        sample_rate: rate,
        channels: channels.len() as u8,
        frames,
        encoder: "oxivorbis".into(),
    })
}

// Hash the bytes as they reach the file instead of retaining the entire stream.
struct HashedFile<'a> {
    file: &'a mut NamedTempFile,
    hash: Sha256,
}

impl Write for HashedFile<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.file.write(bytes)?;
        self.hash.update(&bytes[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn encode_file(
    path: &Path,
    channels: &[&[f32]],
    rate: u32,
    quality: f32,
    serial: u32,
) -> io::Result<String> {
    let path = std::path::absolute(path)?;
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("output has no directory"))?;
    fs::create_dir_all(directory)?;
    // Concurrent encodes to the same destination must not share a staging file.
    let mut temp = NamedTempFile::new_in(directory)?;
    let file = HashedFile {
        file: &mut temp,
        hash: Sha256::new(),
    };
    let mut encoder =
        VorbisWriter::new(BufWriter::new(file), rate, channels.len(), quality, serial)?;
    encoder.write_planar(channels)?;
    let writer = encoder.finish()?.into_inner().map_err(|e| e.into_error())?;
    let hash = writer.hash.finalize();
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| e.error)?;
    Ok(oxitone_core::digest::sha256_text(hash))
}

#[cfg(test)]
#[path = "../tests/unit/encode.rs"]
mod tests;
