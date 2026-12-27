//! Format dispatch, content-hash verification, and channel-layout handling.

mod aiff;
#[cfg(any(
    feature = "decode-flac",
    feature = "decode-mp3",
    feature = "decode-mp4",
    feature = "decode-ogg",
    feature = "decode-aac",
))]
mod compressed;
mod layout;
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

use crate::types::{ChannelLayoutAction, DecodedSample};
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
/// [`ChannelLayoutAction`]); the `channels: 1|2` contract is enforced here.
pub fn decode_bytes(bytes: &[u8], format: SampleFormat) -> Result<DecodedSample, OxitoneError> {
    decode_impl(bytes, format)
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
    let decoded = decode_impl(bytes, sample_ref.format)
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

fn decode_impl(bytes: &[u8], format: SampleFormat) -> Result<DecodedSample, OxitoneError> {
    let (mut decoded, mask) = match format {
        SampleFormat::Wav => wav::decode_wav(bytes)?,
        SampleFormat::Aiff => (aiff::decode_aiff(bytes)?, 0),
        SampleFormat::Flac => {
            #[cfg(feature = "decode-flac")]
            {
                compressed::decode_compressed(bytes, format)?
            }
            #[cfg(not(feature = "decode-flac"))]
            {
                return Err(unsupported("FLAC decoding is not enabled in this build"));
            }
        }
        SampleFormat::Mp3 => {
            #[cfg(feature = "decode-mp3")]
            {
                compressed::decode_compressed(bytes, format)?
            }
            #[cfg(not(feature = "decode-mp3"))]
            {
                return Err(unsupported("MP3 decoding is not enabled in this build"));
            }
        }
        SampleFormat::Mp4 | SampleFormat::M4a => {
            #[cfg(feature = "decode-mp4")]
            {
                compressed::decode_compressed(bytes, format)?
            }
            #[cfg(not(feature = "decode-mp4"))]
            {
                return Err(unsupported("MP4/M4A decoding is not enabled in this build"));
            }
        }
        SampleFormat::Aac => {
            #[cfg(feature = "decode-aac")]
            {
                compressed::decode_compressed(bytes, format)?
            }
            #[cfg(not(feature = "decode-aac"))]
            {
                return Err(unsupported("AAC decoding is not enabled in this build"));
            }
        }
        SampleFormat::Ogg => {
            #[cfg(feature = "decode-ogg")]
            {
                compressed::decode_compressed(bytes, format)?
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
    if mask != 0 && mask.count_ones() as usize != channels {
        return Err(unsupported("channel mask does not match PCM planes"));
    }
    if channels > 2 {
        decoded.channels = layout::downmix(&decoded.channels, mask)?;
        decoded.metadata.channel_layout_action = ChannelLayoutAction::DownmixedToStereo;
    }
    Ok(decoded)
}

/// Split interleaved samples into per-channel planes.
#[cfg(any(
    feature = "decode-flac",
    feature = "decode-mp3",
    feature = "decode-mp4",
    feature = "decode-ogg",
    feature = "decode-aac",
))]
pub(crate) fn deinterleave(interleaved: &[f32], channels: usize) -> Vec<Vec<f32>> {
    let frames = interleaved.len() / channels;
    let mut out = vec![vec![0.0f32; frames]; channels];
    for (i, &sample) in interleaved[..frames * channels].iter().enumerate() {
        out[i % channels][i / channels] = sample;
    }
    out
}
