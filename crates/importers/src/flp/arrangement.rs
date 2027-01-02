//! Playlist item records (32B FL 9–20, 60B FL 21–24, 80B FL 25, 88B FL 26), track info, and markers.

use oxitone_core::{codes, OxitoneError};

use super::event_ids::{PL_ITEM_FLAG_MUTED, PL_LEGACY_BLOCK_ITEM_INDEX};
use super::raw::{RawFlpPlaylistItem, RawFlpPlaylistTrack};

pub const PLAYLIST_ITEM_STRIDE_32: usize = 32;
pub const PLAYLIST_ITEM_STRIDE_60: usize = 60;
/// FL 25.
pub const PLAYLIST_ITEM_STRIDE_80: usize = 80;
pub const PLAYLIST_ITEM_STRIDE_88: usize = 88;
/// Larger stored clip offsets (11 days of audio) are garbage.
const MAX_CHANNEL_OFFSET: f32 = 1.0e9;
const STRETCH_FACTOR_OFFSET: usize = 64;
const FL20_MAX_TRACKS: i32 = 500;
const FL12_MAX_TRACKS: i32 = 199;
const FL9_MAX_BLOCK_TRACKS: i32 = 999;

/// Decode packed `EV_PLAYLIST_ITEMS` records across FL 9/12/20 (32B), FL 21-24 (60B), FL 25 (80B), and
/// FL 26 (88B).
pub fn decode_playlist_items(
    bytes: &[u8],
    is_fl20_plus: bool,
    is_fl25_plus: bool,
) -> Result<Vec<RawFlpPlaylistItem>, OxitoneError> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let stride = select_stride(bytes, is_fl20_plus, is_fl25_plus)?;
    let mut items = Vec::with_capacity(bytes.len() / stride);

    for rec in bytes.chunks_exact(stride) {
        let position_ticks = u32::from_le_bytes([rec[0], rec[1], rec[2], rec[3]]);
        let pattern_base = u16::from_le_bytes([rec[4], rec[5]]);
        let item_index = u16::from_le_bytes([rec[6], rec[7]]);
        let length_ticks = u32::from_le_bytes([rec[8], rec[9], rec[10], rec[11]]);
        let raw_track = i32::from_le_bytes([rec[12], rec[13], rec[14], rec[15]]);
        let flags = u16::from_le_bytes([rec[18], rec[19]]);
        let raw_start_offset = i32::from_le_bytes([rec[24], rec[25], rec[26], rec[27]]);

        // Legacy FL 9 pattern block rows encode `pattern_base == 0`, `item_index == 0x6000`,
        // and store `999 - pattern_index` in `raw_track`.
        let legacy_pattern_index = if pattern_base == 0
            && item_index == PL_LEGACY_BLOCK_ITEM_INDEX
            && (1..=FL9_MAX_BLOCK_TRACKS).contains(&raw_track)
        {
            Some((FL9_MAX_BLOCK_TRACKS - raw_track) as usize)
        } else {
            None
        };

        let track_index = if let Some(pat_idx) = legacy_pattern_index {
            pat_idx.saturating_sub(1)
        } else {
            decode_track_index(raw_track, is_fl20_plus)
        };

        let is_pattern =
            legacy_pattern_index.is_some() || (pattern_base > 0 && item_index >= pattern_base);
        let start_offset_ticks =
            (is_pattern && raw_start_offset > 0).then_some(raw_start_offset as u32);
        let channel_offset = Some(f32::from_bits(raw_start_offset as u32))
            .filter(|offset| !is_pattern && *offset > 0.0 && *offset < MAX_CHANNEL_OFFSET)
            .map(f64::from);

        items.push(RawFlpPlaylistItem {
            position_ticks,
            length_ticks,
            track_index,
            pattern_base,
            item_index,
            legacy_pattern_index,
            muted: (flags & PL_ITEM_FLAG_MUTED) != 0,
            start_offset_ticks,
            channel_offset,
            stretch_factor: decode_stretch_factor(rec),
        });
    }
    Ok(items)
}

/// Select the playlist record stride (`32`, `60`, `80`, or `88`) by divisibility and structural validation
/// of `pattern_base` (`0x5000` or legacy `0x0000` with `0x6000`).
fn select_stride(
    bytes: &[u8],
    is_fl20_plus: bool,
    is_fl25_plus: bool,
) -> Result<usize, OxitoneError> {
    let candidates: &[usize] = if is_fl25_plus {
        &[
            PLAYLIST_ITEM_STRIDE_88,
            PLAYLIST_ITEM_STRIDE_80,
            PLAYLIST_ITEM_STRIDE_60,
            PLAYLIST_ITEM_STRIDE_32,
        ]
    } else if is_fl20_plus {
        &[
            PLAYLIST_ITEM_STRIDE_32,
            PLAYLIST_ITEM_STRIDE_88,
            PLAYLIST_ITEM_STRIDE_60,
        ]
    } else {
        &[
            PLAYLIST_ITEM_STRIDE_32,
            PLAYLIST_ITEM_STRIDE_60,
            PLAYLIST_ITEM_STRIDE_88,
        ]
    };

    let divisible: Vec<usize> = candidates
        .iter()
        .copied()
        .filter(|&s| bytes.len().is_multiple_of(s))
        .collect();
    if divisible.is_empty() {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            format!(
                "unsupported FLP playlist items chunk length {}",
                bytes.len()
            ),
        ));
    }
    if divisible.len() == 1 {
        return Ok(divisible[0]);
    }

    // Multiple candidate strides divide `bytes.len()` (e.g., 352 is divisible by both 32 and 88).
    // Score each stride by how consistently `rec[4..6]` matches a plausible FL `pattern_base`.
    let mut best_stride = divisible[0];
    let mut best_score = -1i64;
    for stride in divisible {
        let mut valid = 0i64;
        let mut total = 0i64;
        for rec in bytes.chunks_exact(stride) {
            total += 1;
            let pbase = u16::from_le_bytes([rec[4], rec[5]]);
            let iidx = u16::from_le_bytes([rec[6], rec[7]]);
            let dur = u32::from_le_bytes([rec[8], rec[9], rec[10], rec[11]]);
            let looks_ok = (pbase == 0x5000 || (pbase == 0 && iidx == PL_LEGACY_BLOCK_ITEM_INDEX))
                && dur < 50_000_000;
            if looks_ok {
                valid += 1;
            }
        }
        let score = if total > 0 { (valid * 1000) / total } else { 0 };
        if score > best_score {
            best_score = score;
            best_stride = stride;
        }
    }
    Ok(best_stride)
}

/// FL 25 clips carry their own stretch as `f64`.
fn decode_stretch_factor(rec: &[u8]) -> f64 {
    rec.get(STRETCH_FACTOR_OFFSET..STRETCH_FACTOR_OFFSET + 8)
        .and_then(|bytes| bytes.try_into().ok())
        .map(f64::from_le_bytes)
        .filter(|factor| factor.is_finite() && *factor > 0.0)
        .unwrap_or(1.0)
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
    if raw_track > 0 && raw_track <= max_tracks && raw_track >= max_tracks / 2 {
        return (max_tracks - raw_track) as usize;
    }
    (raw_track as usize).saturating_sub(1)
}

/// Decode an `EV_PLAYLIST_TRACK_INFO` struct (`index: u32`, `color: u32`, `icon: u32`, `enabled: u8`).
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
