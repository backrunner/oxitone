//! Playlist item records, track info, and time marker decoding for FL 12 and FL 20+.

use oxitone_core::{codes, OxitoneError};

use super::event_ids::PL_ITEM_FLAG_MUTED;
use super::raw::{RawFlpPlaylistItem, RawFlpPlaylistTrack};

pub const PLAYLIST_ITEM_STRIDE_32: usize = 32;
pub const PLAYLIST_ITEM_STRIDE_60: usize = 60;
const FL20_MAX_TRACKS: i32 = 500;
const FL12_MAX_TRACKS: i32 = 199;

/// Decode packed `EV_PLAYLIST_ITEMS` records (supports both 32-byte and 60-byte FL 20+ layouts).
pub fn decode_playlist_items(
    bytes: &[u8],
    is_fl20_plus: bool,
) -> Result<Vec<RawFlpPlaylistItem>, OxitoneError> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let stride = select_stride(bytes.len(), is_fl20_plus)?;
    let mut items = Vec::with_capacity(bytes.len() / stride);

    for rec in bytes.chunks_exact(stride) {
        let position_ticks = u32::from_le_bytes([rec[0], rec[1], rec[2], rec[3]]);
        let pattern_base = u16::from_le_bytes([rec[4], rec[5]]);
        let item_index = u16::from_le_bytes([rec[6], rec[7]]);
        let length_ticks = u32::from_le_bytes([rec[8], rec[9], rec[10], rec[11]]);
        let raw_track = i32::from_le_bytes([rec[12], rec[13], rec[14], rec[15]]);
        let flags = u16::from_le_bytes([rec[18], rec[19]]);
        let raw_start_offset = i32::from_le_bytes([rec[24], rec[25], rec[26], rec[27]]);

        let track_index = decode_track_index(raw_track, is_fl20_plus);
        let is_pattern = pattern_base > 0 && item_index >= pattern_base;
        let start_offset_ticks = if is_pattern {
            if raw_start_offset > 0 {
                Some(raw_start_offset as u32)
            } else {
                None
            }
        } else {
            let as_f32 = f32::from_bits(raw_start_offset as u32);
            if as_f32.is_finite() && as_f32 > 0.0 && as_f32 < 10_000_000.0 {
                Some(as_f32.round() as u32)
            } else {
                None
            }
        };

        items.push(RawFlpPlaylistItem {
            position_ticks,
            length_ticks,
            track_index,
            pattern_base,
            item_index,
            muted: (flags & PL_ITEM_FLAG_MUTED) != 0,
            start_offset_ticks,
        });
    }
    Ok(items)
}

fn select_stride(len: usize, is_fl20_plus: bool) -> Result<usize, OxitoneError> {
    let div60 = len.is_multiple_of(PLAYLIST_ITEM_STRIDE_60);
    let div32 = len.is_multiple_of(PLAYLIST_ITEM_STRIDE_32);
    if is_fl20_plus && div60 && !div32 {
        return Ok(PLAYLIST_ITEM_STRIDE_60);
    }
    if div32 {
        return Ok(PLAYLIST_ITEM_STRIDE_32);
    }
    if div60 {
        return Ok(PLAYLIST_ITEM_STRIDE_60);
    }
    Err(OxitoneError::new(
        codes::INVALID_PROJECT,
        format!("unsupported FLP playlist items chunk length {len}"),
    ))
}

fn decode_track_index(raw_track: i32, is_fl20_plus: bool) -> usize {
    if raw_track < 0 {
        return 0;
    }
    let max_tracks = if is_fl20_plus {
        FL20_MAX_TRACKS
    } else {
        FL12_MAX_TRACKS
    };
    if raw_track <= max_tracks && raw_track > 0 {
        // Modern FL stores reversed track indices (500 - track_1based or 199 - track_1based).
        // When raw_track is near max_tracks, invert to 0-based track order; keep low synthetic
        // indices intact when max_tracks inversion is clearly not used.
        if raw_track >= max_tracks / 2 {
            return (max_tracks - raw_track) as usize;
        }
    }
    (raw_track as usize).saturating_sub(1)
}

/// Decode a `EV_PLAYLIST_TRACK_INFO` struct (`index: u32`, `color: u32`, `icon: u32`, `enabled: u8`).
pub fn decode_playlist_track_info(bytes: &[u8]) -> Option<RawFlpPlaylistTrack> {
    if bytes.len() < 4 {
        return None;
    }
    let raw_index = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    let index = raw_index.saturating_sub(1);
    let enabled = bytes.get(12).copied().unwrap_or(1) != 0;
    Some(RawFlpPlaylistTrack {
        index,
        name: None,
        mute: !enabled,
    })
}

/// Extract tick position from `EV_TIME_MARKER_TIME` (`bits 0..23` = tick, `bits 24..31` = action).
pub fn decode_marker_ticks(raw: u32) -> u32 {
    raw & 0x00FF_FFFF
}
