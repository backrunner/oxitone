//! Audio file decoding via `oxitone-samples` and phase-preserving IEEE 32-bit float stereo WAV stem writer.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use oxitone_core::wire::SampleFormat;

use crate::metal::{StemError, StemResult};

pub fn sanitize_stem_filename(index: usize, name: &str) -> String {
    let mut slug = String::with_capacity(name.len());
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        slug = format!("stem-{index}");
    }
    format!("{index:02}-{slug}.wav")
}

fn detect_format(path: &Path) -> StemResult<SampleFormat> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "wav" | "wave" => Ok(SampleFormat::Wav),
        "aif" | "aiff" => Ok(SampleFormat::Aiff),
        "flac" => Ok(SampleFormat::Flac),
        "mp3" => Ok(SampleFormat::Mp3),
        "m4a" | "mp4" => Ok(SampleFormat::Mp4),
        "ogg" | "oga" => Ok(SampleFormat::Ogg),
        "aac" => Ok(SampleFormat::Aac),
        other => Err(StemError::Audio(format!(
            "Unsupported input audio extension '.{other}' for {}",
            path.display()
        ))),
    }
}

/// Read an audio file into non-interleaved stereo `[2, frames]` (`len == 2 * frames`) + `(frames, sample_rate)`.
pub fn read_audio_stereo(path: &Path) -> StemResult<(Vec<f32>, usize, u32)> {
    let fmt = detect_format(path)?;
    let bytes = std::fs::read(path)?;
    let decoded = oxitone_samples::decode_bytes(&bytes, fmt)
        .map_err(|e| StemError::Audio(format!("{}: {}", path.display(), e.message)))?;
    let frames = decoded.frames() as usize;
    if frames == 0 || decoded.channels.is_empty() {
        return Err(StemError::Audio(format!(
            "Decoded empty audio from {}",
            path.display()
        )));
    }

    let mut stereo = Vec::with_capacity(2 * frames);
    if decoded.channels.len() == 1 {
        stereo.extend_from_slice(&decoded.channels[0]);
        stereo.extend_from_slice(&decoded.channels[0]);
    } else {
        stereo.extend_from_slice(&decoded.channels[0]);
        stereo.extend_from_slice(&decoded.channels[1]);
    }
    Ok((stereo, frames, decoded.sample_rate))
}

/// Convert interleaved stereo `[L0, R0, L1, R1, ...]` into non-interleaved `[2, frames]`.
pub fn deinterleave_stereo(interleaved: &[f32]) -> (Vec<f32>, usize) {
    let frames = interleaved.len() / 2;
    let mut ch_first = vec![0.0_f32; 2 * frames];
    for i in 0..frames {
        ch_first[i] = interleaved[i * 2];
        ch_first[frames + i] = interleaved[i * 2 + 1];
    }
    (ch_first, frames)
}

/// Export a separated stem as IEEE 32-bit float stereo WAV without gain renormalization so `sum(stems) == mix`.
pub fn write_stem_wav_f32_atomic(
    path: &Path,
    pcm_stereo_ch_first: &[f32],
    frames: usize,
    sample_rate: u32,
) -> StemResult<()> {
    assert_eq!(pcm_stereo_ch_first.len(), 2 * frames);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let channels = 2u16;
    let bits_per_sample = 32u16;
    let bytes_per_sample = 4u32;
    let block_align = channels * (bytes_per_sample as u16);
    let byte_rate = sample_rate * (block_align as u32);
    let data_bytes = (frames as u32) * (block_align as u32);
    // Standard WAVE_FORMAT_IEEE_FLOAT (format tag 3) includes 18-byte fmt + 12-byte fact chunk.
    let riff_size = 4u32 + (8 + 18) + (8 + 4) + (8 + data_bytes);

    let tmp_path = path.with_extension(format!("tmp-{}.wav", std::process::id()));
    let res = (|| -> std::io::Result<()> {
        let file = File::create(&tmp_path)?;
        let mut w = BufWriter::with_capacity(256 * 1024, file);
        w.write_all(b"RIFF")?;
        w.write_all(&riff_size.to_le_bytes())?;
        w.write_all(b"WAVE")?;

        w.write_all(b"fmt ")?;
        w.write_all(&18u32.to_le_bytes())?;
        w.write_all(&3u16.to_le_bytes())?; // WAVE_FORMAT_IEEE_FLOAT
        w.write_all(&channels.to_le_bytes())?;
        w.write_all(&sample_rate.to_le_bytes())?;
        w.write_all(&byte_rate.to_le_bytes())?;
        w.write_all(&block_align.to_le_bytes())?;
        w.write_all(&bits_per_sample.to_le_bytes())?;
        w.write_all(&0u16.to_le_bytes())?; // cbSize = 0

        w.write_all(b"fact")?;
        w.write_all(&4u32.to_le_bytes())?;
        w.write_all(&(frames as u32).to_le_bytes())?;

        w.write_all(b"data")?;
        w.write_all(&data_bytes.to_le_bytes())?;
        let left = &pcm_stereo_ch_first[..frames];
        let right = &pcm_stereo_ch_first[frames..2 * frames];
        for i in 0..frames {
            w.write_all(&left[i].to_le_bytes())?;
            w.write_all(&right[i].to_le_bytes())?;
        }
        w.flush()?;
        let inner = w.into_inner().map_err(|e| e.into_error())?;
        inner.sync_all()?;
        std::fs::rename(&tmp_path, path)
    })();

    if res.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
    res?;
    Ok(())
}
