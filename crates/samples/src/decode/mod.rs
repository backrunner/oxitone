//! Format dispatch, content-hash verification, and channel-layout handling.

#[cfg(feature = "decode-aac")]
mod adts;
mod aiff;
#[cfg(any(
    feature = "decode-flac",
    feature = "decode-mp3",
    feature = "decode-mp4",
    feature = "decode-ogg",
    feature = "decode-aac",
))]
mod compressed;
#[cfg(test)]
#[path = "../../tests/unit/decode/tests.rs"]
mod tests;
mod wav;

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
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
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
    decode_impl(bytes, sample_ref.format)
        .map_err(|e| OxitoneError::with_path(e.code, e.message, sample_ref.asset_uri.clone()))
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
    let mut decoded = match format {
        SampleFormat::Wav => wav::decode_wav(bytes)?,
        SampleFormat::Aiff => aiff::decode_aiff(bytes)?,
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
    if channels > 2 {
        decoded.channels = downmix_to_stereo(&decoded.channels);
        decoded.metadata.channel_layout_action = ChannelLayoutAction::DownmixedToStereo;
    }
    Ok(decoded)
}

/// ITU-R BS.775-style fold of multi-channel audio (> 2 planar channels) to stereo:
/// - 3ch (L, R, C): C folds equally to L and R at 1/√2.
/// - 4ch (L, R, Ls, Rs): Ls → L, Rs → R at 1/√2.
/// - 5ch (L, R, C, Ls, Rs): C equally to L/R, Ls → L, Rs → R at 1/√2.
/// - 6ch (5.1: L, R, C, LFE, Ls, Rs) & 7+ch: C equally at 1/√2, LFE equally at 0.5,
///   remaining surround pairs fold left/right at 1/√2 (odd trailing channel equally).
pub(crate) fn downmix_to_stereo(channels: &[Vec<f32>]) -> Vec<Vec<f32>> {
    const FOLD: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const LFE_FOLD: f32 = 0.5;
    let frames = channels[0].len();
    let mut left = channels[0].clone();
    let mut right = channels
        .get(1)
        .cloned()
        .unwrap_or_else(|| vec![0.0; frames]);
    let add_both = |l: &mut [f32], r: &mut [f32], src: &[f32], gain: f32| {
        for ((dl, dr), &s) in l.iter_mut().zip(r.iter_mut()).zip(src.iter()) {
            let v = s * gain;
            *dl += v;
            *dr += v;
        }
    };
    let add_one = |dst: &mut [f32], src: &[f32], gain: f32| {
        for (d, &s) in dst.iter_mut().zip(src.iter()) {
            *d += s * gain;
        }
    };
    match channels.len() {
        3 => add_both(&mut left, &mut right, &channels[2], FOLD),
        4 => {
            add_one(&mut left, &channels[2], FOLD);
            add_one(&mut right, &channels[3], FOLD);
        }
        5 => {
            add_both(&mut left, &mut right, &channels[2], FOLD);
            add_one(&mut left, &channels[3], FOLD);
            add_one(&mut right, &channels[4], FOLD);
        }
        n if n >= 6 => {
            add_both(&mut left, &mut right, &channels[2], FOLD);
            add_both(&mut left, &mut right, &channels[3], LFE_FOLD);
            let mut idx = 4;
            while idx + 1 < n {
                add_one(&mut left, &channels[idx], FOLD);
                add_one(&mut right, &channels[idx + 1], FOLD);
                idx += 2;
            }
            if idx < n {
                add_both(&mut left, &mut right, &channels[idx], FOLD);
            }
        }
        _ => {}
    }
    vec![left, right]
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
