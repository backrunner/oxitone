//! Format dispatch, content-hash verification, and channel-layout handling.

mod aiff;
mod aiff_layout;
#[cfg(any(
    feature = "decode-mp3",
    feature = "decode-mp4",
    feature = "decode-ogg",
    feature = "decode-aac",
))]
mod compressed;
#[cfg(feature = "decode-flac")]
mod flac;
mod layout;
#[cfg(feature = "decode-mp4")]
mod mp4;
#[cfg(feature = "decode-ogg")]
mod ogg;
mod pcm;
#[cfg(test)]
#[path = "../../tests/unit/decode/precision.rs"]
mod precision;
#[cfg(test)]
#[path = "../../tests/unit/decode/tests.rs"]
mod tests;
mod wav;
pub use wav::PcmWavReader;

use std::path::Path;

use oxitone_core::error::codes;
use oxitone_core::wire::{SampleFormat, SampleRef};
use oxitone_core::OxitoneError;
use sha2::{Digest, Sha256};

use crate::types::DecodedSample;
use crate::SAMPLE_FORMAT_UNSUPPORTED;

pub(crate) fn asset_err(code: &'static str, message: impl Into<String>) -> OxitoneError {
    OxitoneError::new(code, message)
}

pub(crate) fn unsupported(message: impl Into<String>) -> OxitoneError {
    OxitoneError::new(SAMPLE_FORMAT_UNSUPPORTED, message)
}

/// Lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    oxitone_core::digest::sha256_text(Sha256::digest(bytes))
}

/// Decode `bytes` as `format` into non-interleaved `f32`. No hash check; use
/// [`decode_asset`] when a [`SampleRef`] with a declared hash is available.
///
/// Sources with more than two channels are downmixed to stereo (see
/// [`crate::ChannelLayoutAction`]); the `channels: 1|2` contract is enforced here.
pub fn decode_bytes(bytes: &[u8], format: SampleFormat) -> Result<DecodedSample, OxitoneError> {
    decode_bytes_with_limit(bytes, format, usize::MAX)
}

/// Verify the SHA-256 content hash declared by `sample_ref`, then decode.
/// A mismatch reports `AssetUnavailable` with the asset URI and format.
pub fn decode_asset(bytes: &[u8], sample_ref: &SampleRef) -> Result<DecodedSample, OxitoneError> {
    let actual = sha256_hex(bytes);
    if !actual.eq_ignore_ascii_case(&sample_ref.sha256) {
        return Err(OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!(
                "content hash mismatch for {:?} asset: expected {}, got {actual}",
                sample_ref.format, sample_ref.sha256
            ),
            sample_ref.asset_uri.clone(),
        ));
    }
    let decoded = decode_bytes(bytes, sample_ref.format)
        .map_err(|e| OxitoneError::with_path(e.code, e.message, sample_ref.asset_uri.clone()))?;
    if decoded.sample_rate != sample_ref.sample_rate
        || decoded.channels.len() != usize::from(sample_ref.channels)
        || decoded.frames() != sample_ref.frames
    {
        return Err(OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!(
                "sample metadata mismatch: decoded {} Hz, {} channels, {} frames, expected {} Hz, {} channels, {} frames",
                decoded.sample_rate, decoded.channels.len(), decoded.frames(),
                sample_ref.sample_rate, sample_ref.channels, sample_ref.frames,
            ),
            sample_ref.asset_uri.clone(),
        ));
    }
    Ok(decoded)
}

/// Read `path` and decode against `sample_ref`. I/O failure reports
/// `AssetUnavailable` with the asset path.
pub fn load_asset(path: &Path, sample_ref: &SampleRef) -> Result<DecodedSample, OxitoneError> {
    let bytes = std::fs::read(path).map_err(|e| {
        OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!("failed to read asset: {e}"),
            path.display().to_string(),
        )
    })?;
    decode_asset(&bytes, sample_ref)
}

/// Minimum space for full precision planes during decode, including the
/// simultaneous stereo output of the downmixer for multichannel sources.
pub fn decode_pcm_bytes(frames: u64, source_channels: u8) -> u128 {
    let planes = u128::from(source_channels) + if source_channels > 2 { 2 } else { 0 };
    u128::from(frames) * planes * size_of::<f32>() as u128
}

fn check_pcm_size(frames: u64, channels: usize, limit: usize) -> Result<(), OxitoneError> {
    let channels = u8::try_from(channels).map_err(|_| unsupported("invalid channel count"))?;
    if decode_pcm_bytes(frames, channels) > limit as u128 {
        return Err(asset_err(
            codes::BUDGET_EXCEEDED,
            "decoded PCM exceeds available memory",
        ));
    }
    Ok(())
}

/// As [`decode_bytes`], with a byte budget for decoded PCM. Decoder scratch,
/// encoded data, allocator overhead and reserved capacity are separate.
pub fn decode_bytes_with_limit(
    bytes: &[u8],
    format: SampleFormat,
    max_pcm_bytes: usize,
) -> Result<DecodedSample, OxitoneError> {
    let payload = after_id3v2(bytes).ok_or_else(|| unsupported("invalid leading ID3v2 tag"))?;
    let (mut decoded, order) = match format {
        SampleFormat::Wav => wav::decode_wav(payload, max_pcm_bytes)?,
        SampleFormat::Aiff => aiff::decode_aiff(payload, max_pcm_bytes)?,
        SampleFormat::Flac => {
            #[cfg(feature = "decode-flac")]
            {
                flac::decode_flac(payload, max_pcm_bytes)?
            }
            #[cfg(not(feature = "decode-flac"))]
            {
                return Err(unsupported("FLAC decoding is not enabled in this build"));
            }
        }
        SampleFormat::Mp3 => {
            #[cfg(feature = "decode-mp3")]
            {
                compressed::decode_compressed(payload, format, max_pcm_bytes)?
            }
            #[cfg(not(feature = "decode-mp3"))]
            {
                return Err(unsupported("MP3 decoding is not enabled in this build"));
            }
        }
        SampleFormat::Mp4 | SampleFormat::M4a => {
            #[cfg(feature = "decode-mp4")]
            {
                compressed::decode_compressed(payload, format, max_pcm_bytes)?
            }
            #[cfg(not(feature = "decode-mp4"))]
            {
                return Err(unsupported("MP4/M4A decoding is not enabled in this build"));
            }
        }
        SampleFormat::Aac => {
            #[cfg(feature = "decode-aac")]
            {
                compressed::decode_compressed(payload, format, max_pcm_bytes)?
            }
            #[cfg(not(feature = "decode-aac"))]
            {
                return Err(unsupported("AAC decoding is not enabled in this build"));
            }
        }
        SampleFormat::Ogg => {
            #[cfg(feature = "decode-ogg")]
            {
                compressed::decode_compressed(payload, format, max_pcm_bytes)?
            }
            #[cfg(not(feature = "decode-ogg"))]
            {
                return Err(unsupported(
                    "Ogg Vorbis decoding is not enabled in this build",
                ));
            }
        }
    };
    decoded.metadata.sha256 = sha256_hex(bytes);
    decoded.metadata.format = format;
    let channels = decoded.channels.len();
    if decoded.frames() == 0 || decoded.sample_rate == 0 || channels > u8::MAX as usize {
        return Err(unsupported(
            "invalid sample rate, channel count or empty PCM",
        ));
    }
    order.apply(&mut decoded)?;
    Ok(decoded)
}

/// ID3 is metadata, not an MP3 signature. Skip leading tags when looking for
/// the actual audio container. The asset hash still covers the original bytes.
pub(crate) fn after_id3v2(mut bytes: &[u8]) -> Option<&[u8]> {
    while bytes.starts_with(b"ID3") {
        let header = bytes.first_chunk::<10>()?;
        if !matches!(header[3], 2..=4) || header[4] == 0xff {
            return None;
        }
        let mut size = 0usize;
        for &byte in &header[6..10] {
            if byte & 0x80 != 0 {
                return None;
            }
            size = (size << 7) | usize::from(byte);
        }
        let footer = header[3] == 4 && header[5] & 0x10 != 0;
        bytes = bytes.get(10 + size..)?;
        if footer {
            if !bytes.starts_with(b"3DI") {
                return None;
            }
            bytes = bytes.get(10..)?;
        }
    }
    Some(bytes)
}
