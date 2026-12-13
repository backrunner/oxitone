//! Ogg Vorbis export (06-format-and-export.md §Ogg Vorbis 导出): decode any
//! importable file, take a frame range, encode with aoTuV libvorbis in
//! quality VBR, and publish the file atomically. Control thread only; the
//! output is reproducible (the stream serial comes from the encoded audio).

use std::fs;
use std::io::Write;
use std::num::{NonZeroU32, NonZeroU8};
use std::path::Path;

use oxitone_core::wire::{EncodeOggVorbisRequest, EncodedAudioInfo, SampleFormat};
use oxitone_core::{codes, version::check_protocol_version, OxitoneError, PROTOCOL_VERSION};
use sha2::{Digest, Sha256};
use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoderBuilder};

use crate::inspect::{read_sample, validate_path};

/// Default quality when the request leaves it out.
pub const DEFAULT_QUALITY: f32 = 0.4;
/// Frames handed to libvorbis at a time (its documented sweet spot is ~1024).
const BLOCK: usize = 4096;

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
                start + frames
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
    let serial = i32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]]);

    let bytes =
        encode(&channels, rate, quality, serial).map_err(|e| encode_failed(e, &request.output))?;
    publish(Path::new(&request.output), &bytes).map_err(|e| encode_failed(e, &request.output))?;
    Ok(EncodedAudioInfo {
        protocol_version: PROTOCOL_VERSION.into(),
        path: request.output.clone(),
        sha256: oxitone_core::digest::sha256_text(Sha256::digest(&bytes)),
        format: SampleFormat::Ogg,
        sample_rate: rate,
        channels: channels.len() as u8,
        frames,
        encoder: "aotuv-lancer-libvorbis".into(),
    })
}

fn encode(channels: &[&[f32]], rate: u32, quality: f32, serial: i32) -> Result<Vec<u8>, String> {
    let rate = NonZeroU32::new(rate).ok_or("sample rate is zero")?;
    let count = NonZeroU8::new(channels.len() as u8).ok_or("no channels")?;
    let mut encoder = VorbisEncoderBuilder::new_with_serial(rate, count, Vec::new(), serial)
        .bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
            target_quality: quality,
        })
        .build()
        .map_err(|e| e.to_string())?;
    let frames = channels[0].len();
    // Out-of-range samples would wrap in the codec's integer stages; the
    // delivered loudness never reaches them, but a stray peak must not crack.
    let mut block: Vec<Vec<f32>> = vec![Vec::with_capacity(BLOCK); channels.len()];
    let mut at = 0;
    while at < frames {
        let end = (at + BLOCK).min(frames);
        for (out, ch) in block.iter_mut().zip(channels) {
            out.clear();
            out.extend(ch[at..end].iter().map(|v| v.clamp(-1.0, 1.0)));
        }
        encoder
            .encode_audio_block(&block)
            .map_err(|e| e.to_string())?;
        at = end;
    }
    encoder.finish().map_err(|e| e.to_string())
}

/// Write beside the destination and rename over it, so a reader never sees
/// a half-written file.
fn publish(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let path = std::path::absolute(path)?;
    let directory = path
        .parent()
        .ok_or_else(|| std::io::Error::other("output has no directory"))?;
    fs::create_dir_all(directory)?;
    let temp = directory.join(format!(
        ".{}.oxitone-{}.tmp",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("encode"),
        std::process::id()
    ));
    let result = (|| {
        let mut file = fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temp, &path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
#[path = "../tests/unit/encode.rs"]
mod tests;
