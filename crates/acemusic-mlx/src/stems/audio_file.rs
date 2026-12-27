//! Audio file decoding via `oxitone-samples` and phase-preserving IEEE 32-bit float stereo WAV stem writer.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use std::sync::atomic::{AtomicU64, Ordering};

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

/// Read an audio file into non-interleaved stereo `[2, frames]` (`len == 2 * frames`) + `(frames, sample_rate)`.
pub fn read_audio_stereo(path: &Path) -> StemResult<(Vec<f32>, usize, u32)> {
    let decoded = oxitone_samples::read_sample(path)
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
pub fn deinterleave_stereo(interleaved: &[f32]) -> StemResult<(Vec<f32>, usize)> {
    if interleaved.is_empty() || !interleaved.len().is_multiple_of(2) {
        return Err(StemError::Audio(
            "expected complete stereo PCM frames".into(),
        ));
    }
    let frames = interleaved.len() / 2;
    let mut ch_first = vec![0.0_f32; 2 * frames];
    for i in 0..frames {
        ch_first[i] = interleaved[i * 2];
        ch_first[frames + i] = interleaved[i * 2 + 1];
    }
    Ok((ch_first, frames))
}

/// Export a separated stem as IEEE 32-bit float stereo WAV without gain renormalization.
pub fn write_stem_wav_f32_atomic(
    path: &Path,
    pcm_stereo_ch_first: &[f32],
    frames: usize,
    sample_rate: u32,
) -> StemResult<()> {
    write_float_wav(path, pcm_stereo_ch_first, frames, sample_rate, |i| {
        [pcm_stereo_ch_first[i], pcm_stereo_ch_first[i + frames]]
    })
}

/// Generated mixes stay at the same precision as separated stems.
pub fn write_mix_wav_f32_atomic(path: &Path, pcm: &[f32], sample_rate: u32) -> StemResult<()> {
    write_float_wav(path, pcm, pcm.len() / 2, sample_rate, |i| {
        [pcm[2 * i], pcm[2 * i + 1]]
    })
}

fn write_float_wav(
    path: &Path,
    pcm: &[f32],
    frames: usize,
    sample_rate: u32,
    frame: impl Fn(usize) -> [f32; 2],
) -> StemResult<()> {
    if frames == 0 || frames.checked_mul(2) != Some(pcm.len()) || pcm.iter().any(|x| !x.is_finite())
    {
        return Err(StemError::Audio(
            "expected finite, complete stereo PCM".into(),
        ));
    }
    let byte_rate = sample_rate
        .checked_mul(8)
        .filter(|v| *v != 0)
        .ok_or_else(|| StemError::Audio("invalid WAV sample rate".into()))?;
    let data_bytes = u32::try_from(frames)
        .ok()
        .and_then(|n| n.checked_mul(8))
        .filter(|n| *n <= u32::MAX - 50)
        .ok_or_else(|| StemError::Audio("mix exceeds RIFF limit".into()))?;

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let channels = 2u16;
    let bits_per_sample = 32u16;
    let bytes_per_sample = 4u32;
    let block_align = channels * (bytes_per_sample as u16);
    // Standard WAVE_FORMAT_IEEE_FLOAT (format tag 3) includes 18-byte fmt + 12-byte fact chunk.
    let riff_size = 4u32 + (8 + 18) + (8 + 4) + (8 + data_bytes);

    static NEXT: AtomicU64 = AtomicU64::new(0);
    let seq = NEXT.fetch_add(1, Ordering::Relaxed);
    let tmp_path = path.with_extension(format!("tmp-{}-{seq}.wav", std::process::id()));
    let file = File::create_new(&tmp_path)?;
    let res = (|| -> std::io::Result<()> {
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
        for i in 0..frames {
            let [l, r] = frame(i);
            w.write_all(&l.to_le_bytes())?;
            w.write_all(&r.to_le_bytes())?;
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

#[cfg(test)]
#[path = "../../tests/unit/audio_file.rs"]
mod tests;
