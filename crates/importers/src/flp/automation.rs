//! FL Studio automation clip envelope decoding and parameter target resolution.

use super::raw::{RawFlpAutomationData, RawFlpAutomationLink, RawFlpAutomationPoint};
use crate::ir::{ImportedAutomationTarget, ImportedCurveMode};

pub const AUTO_POINT_SIZE: usize = 24;

// Well-known target param IDs in `EV_AUTOMATION_LINK` (12-byte records).
pub const LINK_TARGET_TEMPO: u32 = 0x0000_0005;
pub const LINK_TARGET_CHANNEL_VOL: u32 = 0x0001_0000;
pub const LINK_TARGET_CHANNEL_PAN: u32 = 0x0001_0001;
pub const LINK_TARGET_CHANNEL_MUTE: u32 = 0x0001_0002;
pub const LINK_TARGET_MIXER_VOL: u32 = 0x0002_0000;
pub const LINK_TARGET_MIXER_PAN: u32 = 0x0002_0001;
pub const LINK_TARGET_MIXER_MUTE: u32 = 0x0002_0002;

/// Decode `EV_AUTOMATION_DATA` / `EV_AUTOMATION_CHANNELS` payload into envelope points.
///
/// Format:
/// - 16-byte header (`version: u32`, `point_count: u32`, `min_val: f32`, `max_val: f32`) OR
///   FL 20+ 24-byte header (`u32`, `u32`, `point_count: u32`, ...).
/// - Followed by `point_count` records of 24 bytes each:
///   `[0..8] delta_beats: f64`, `[8..16] value: f64`, `[16..20] tension: f32`, `[20..24] mode_flags: u32`.
pub fn decode_automation_data(bytes: &[u8]) -> Option<RawFlpAutomationData> {
    if bytes.len() < 16 {
        return None;
    }
    let (header_len, point_count, min_value, max_value) = parse_header(bytes)?;
    let body = bytes.get(header_len..)?;
    let max_points = body.len() / AUTO_POINT_SIZE;
    let count = (point_count as usize).min(max_points);
    if count == 0 {
        return None;
    }
    let mut points = Vec::with_capacity(count);
    let mut acc_beats = 0.0f64;
    for rec in body.chunks_exact(AUTO_POINT_SIZE).take(count) {
        let delta = f64::from_le_bytes([
            rec[0], rec[1], rec[2], rec[3], rec[4], rec[5], rec[6], rec[7],
        ]);
        let value = f64::from_le_bytes([
            rec[8], rec[9], rec[10], rec[11], rec[12], rec[13], rec[14], rec[15],
        ]);
        let tension = f32::from_le_bytes([rec[16], rec[17], rec[18], rec[19]]);
        let flags = u32::from_le_bytes([rec[20], rec[21], rec[22], rec[23]]);
        if !delta.is_finite() || !value.is_finite() {
            continue;
        }
        if delta >= 0.0 {
            acc_beats += delta;
        }
        points.push(RawFlpAutomationPoint {
            beat_offset: acc_beats,
            value: value.clamp(0.0, 1.0),
            tension: if tension.is_finite() {
                tension.clamp(-1.0, 1.0)
            } else {
                0.0
            },
            mode: (flags & 0xFF) as u8,
        });
    }
    if points.is_empty() {
        return None;
    }
    Some(RawFlpAutomationData {
        points,
        min_value,
        max_value,
    })
}

fn parse_header(bytes: &[u8]) -> Option<(usize, u32, f64, f64)> {
    // Clean 16-byte header: [version: u32][count: u32][min: f32][max: f32]
    let count16 = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if count16 > 0 && bytes.len() >= 16 + (count16 as usize) * AUTO_POINT_SIZE {
        let min_v = f32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as f64;
        let max_v = f32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as f64;
        let min_v = if min_v.is_finite() { min_v } else { 0.0 };
        let max_v = if max_v.is_finite() { max_v } else { 1.0 };
        return Some((16, count16, min_v, max_v));
    }
    // Modern FL 20+ 24-byte header variant: point count at offset 8.
    if bytes.len() >= 24 {
        let count24 = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        if count24 > 0 && bytes.len() >= 24 + (count24 as usize) * AUTO_POINT_SIZE {
            return Some((24, count24, 0.0, 1.0));
        }
    }
    None
}

/// Decode `EV_AUTOMATION_LINK` 12-byte link records: `[channel: u16][slot: u16][param: u32][reserved: u32]`.
pub fn decode_automation_links(bytes: &[u8]) -> Vec<RawFlpAutomationLink> {
    let mut links = Vec::new();
    for rec in bytes.chunks_exact(12) {
        let channel_index = u16::from_le_bytes([rec[0], rec[1]]) as usize;
        let target_slot = u16::from_le_bytes([rec[2], rec[3]]);
        let target_param = u32::from_le_bytes([rec[4], rec[5], rec[6], rec[7]]);
        links.push(RawFlpAutomationLink {
            channel_index,
            target_param,
            target_slot,
        });
    }
    links
}

/// Map an FL curve mode byte + tension to the normalized IR curve mode.
/// Returns `(curve_mode, approximated)` where `approximated` is true for FL-specific shapes
/// (Stairs/Wave/Pulse/DoubleCurve) downgraded to linear/smooth/tension in MVP.
pub fn map_curve_mode(mode: u8, tension: f32) -> (ImportedCurveMode, bool) {
    match mode {
        2 => (ImportedCurveMode::Step, false),
        10 => (ImportedCurveMode::Smooth, false),
        0 | 7 | 11 => {
            if tension.abs() < 1e-4 {
                (ImportedCurveMode::Linear, false)
            } else {
                (ImportedCurveMode::Tension(f64::from(tension)), false)
            }
        }
        _ => {
            if tension.abs() < 1e-4 {
                (ImportedCurveMode::Linear, true)
            } else {
                (ImportedCurveMode::Tension(f64::from(tension)), true)
            }
        }
    }
}

/// Map a parsed `RawFlpAutomationLink` to a normalized [`ImportedAutomationTarget`].
pub fn resolve_link_target(link: &RawFlpAutomationLink) -> ImportedAutomationTarget {
    match link.target_param {
        LINK_TARGET_TEMPO => ImportedAutomationTarget::ProjectTempo,
        LINK_TARGET_CHANNEL_VOL => {
            ImportedAutomationTarget::ChannelLevel(link.target_slot as usize)
        }
        LINK_TARGET_CHANNEL_PAN => ImportedAutomationTarget::ChannelPan(link.target_slot as usize),
        LINK_TARGET_CHANNEL_MUTE => {
            ImportedAutomationTarget::ChannelMute(link.target_slot as usize)
        }
        LINK_TARGET_MIXER_VOL => ImportedAutomationTarget::MixerLevel(link.target_slot as usize),
        LINK_TARGET_MIXER_PAN => ImportedAutomationTarget::MixerBalance(link.target_slot as usize),
        LINK_TARGET_MIXER_MUTE => ImportedAutomationTarget::MixerMute(link.target_slot as usize),
        other => ImportedAutomationTarget::Unresolved(format!(
            "flp.param(0x{other:08x}, slot={})",
            link.target_slot
        )),
    }
}
