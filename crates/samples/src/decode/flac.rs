//! Lossless FLAC import. Undo stereo decorrelation at full integer width
//! before a single conversion to the engine's planar f32.

use oxitone_core::wire::SampleFormat;
use oxitone_core::{codes, OxitoneError};
use rusty_flac::DecodeError;

use super::{asset_err, unsupported};
use crate::types::{ChannelLayoutAction, DecodedSample, SampleMetadata};

fn decode_error(error: DecodeError) -> OxitoneError {
    match error {
        DecodeError::NotFlac => unsupported("missing FLAC stream information"),
        _ => asset_err(
            codes::ASSET_UNAVAILABLE,
            format!("FLAC decode failed: {error}"),
        ),
    }
}

// A few highly compressed frames can expand to a large amount of PCM. For
// an unknown total, count frames with a reusable one-block buffer before
// allowing the whole-file decoder to allocate. Keep all integrity checks.
fn check_length(bytes: &[u8], limit: usize) -> Result<(), OxitoneError> {
    let mut decoder = rusty_flac::Decoder::new(bytes).map_err(decode_error)?;
    let info = decoder.streaminfo();
    let count = info.channels as usize;
    if info.total_samples != 0 {
        return super::check_pcm_size(info.total_samples, count, limit);
    }
    let mut block = vec![Vec::new(); count];
    let mut frames = 0u64;
    while let Some(n) = decoder.next_frame(&mut block).map_err(decode_error)? {
        frames = frames.saturating_add(n as u64);
        super::check_pcm_size(frames, count, limit)?;
        for plane in &mut block {
            plane.clear();
        }
    }
    Ok(())
}

pub(super) fn decode_flac(
    bytes: &[u8],
    max_pcm_bytes: usize,
) -> Result<(DecodedSample, super::layout::Order), OxitoneError> {
    if max_pcm_bytes != usize::MAX {
        check_length(bytes, max_pcm_bytes)?;
    }
    // 32-bit left/side, side/right and mid/side need a 33-bit difference
    // channel. The decoder keeps it in i64 and checks each frame's CRC,
    // sequence, sample count and the optional STREAMINFO PCM checksum.
    let (info, planes) = rusty_flac::decode_verified(bytes).map_err(decode_error)?;
    let mask = channel_mask(bytes, planes.len())?;
    let scale = 1.0 / (1u32 << (info.bits_per_sample - 1)) as f32;
    let channels = planes
        .into_iter()
        .map(|plane| plane.into_iter().map(|v| v as f32 * scale).collect())
        .collect();
    Ok((
        DecodedSample {
            channels,
            sample_rate: info.sample_rate,
            loop_points: None,
            metadata: SampleMetadata {
                sha256: String::new(),
                format: SampleFormat::Flac,
                source_sample_rate: info.sample_rate,
                source_channels: info.channels as u8,
                source_bit_depth: Some(info.bits_per_sample as u8),
                channel_layout_action: ChannelLayoutAction::Kept,
                decoder: Some("rusty_flac 0.7".into()),
            },
        },
        super::layout::Order::Mask(mask),
    ))
}

// RFC 9639 sections 8.6.2 and 9.1.3. Seven-channel FLAC places the rear
// center before the two side speakers. Tagged layouts use WAVE bit order.
fn channel_mask(bytes: &[u8], count: usize) -> Result<u64, OxitoneError> {
    const DEFAULTS: [u64; 8] = [0x4, 0x3, 0x7, 0x33, 0x37, 0x3f, 0x70f, 0x63f];
    let default = DEFAULTS[count - 1];
    let mut blocks = &bytes[4..];
    while let Some((header, rest)) = blocks.split_at_checked(4) {
        let len = u32::from_be_bytes([0, header[1], header[2], header[3]]) as usize;
        let (payload, next) = rest
            .split_at_checked(len)
            .ok_or_else(|| unsupported("truncated FLAC metadata"))?;
        if header[0] & 0x7f == 4 {
            if let Some(value) = mask_field(payload) {
                let text = std::str::from_utf8(value).unwrap_or_default().trim();
                let mask = text
                    .strip_prefix("0x")
                    .or_else(|| text.strip_prefix("0X"))
                    .and_then(|s| u32::from_str_radix(s, 16).ok())
                    .ok_or_else(|| unsupported("invalid FLAC channel mask"))?;
                return Ok(if mask == 0 { default } else { u64::from(mask) });
            }
        }
        if header[0] & 0x80 != 0 {
            break;
        }
        blocks = next;
    }
    Ok(default)
}

fn mask_field(mut comments: &[u8]) -> Option<&[u8]> {
    fn number(bytes: &mut &[u8]) -> Option<usize> {
        let (n, tail) = bytes.split_first_chunk::<4>()?;
        *bytes = tail;
        Some(u32::from_le_bytes(*n) as usize)
    }
    let vendor = number(&mut comments)?;
    comments = comments.get(vendor..)?;
    for _ in 0..number(&mut comments)? {
        let len = number(&mut comments)?;
        let (field, next) = comments.split_at_checked(len)?;
        comments = next;
        const KEY: &[u8] = b"WAVEFORMATEXTENSIBLE_CHANNEL_MASK=";
        if let Some((key, value)) = field.split_at_checked(KEY.len()) {
            if key.eq_ignore_ascii_case(KEY) {
                return Some(value);
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "../../tests/unit/decode/flac.rs"]
mod tests;
