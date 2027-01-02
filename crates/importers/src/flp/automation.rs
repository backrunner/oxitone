//! FL Studio automation clip envelope (`EV_AUTOMATION_CHANNELS` 234), initial control values
//! (`EV_INIT_CONTROLS` 216) and remote-control link (`EV_AUTOMATION_LINK` 227) decoding.

use super::event_ids::{
    GLOBAL_HI_BASE, GLOBAL_LO_MASTER_VOL, GLOBAL_LO_TEMPO, MIXER_LO_PAN, MIXER_LO_VOLUME,
};
use super::mixer::{decode_mixer_hi, decode_send_destination};
use super::raw::{RawFlpAutomationData, RawFlpAutomationLink, RawFlpAutomationPoint};
use crate::ir::{ImportedAutomationTarget, ImportedCurveMode};

pub const AUTO_POINT_SIZE: usize = 24;
pub const AUTO_LINK_RECORD_SIZE: usize = 20;
const INIT_CONTROL_RECORD_SIZE: usize = 12;

// Canonical packed 32-bit target IDs inside `EV_AUTOMATION_LINK` (227) `[..][param_id: u32][..]`.
pub const LINK_TARGET_TEMPO: u32 = ((GLOBAL_HI_BASE as u32) << 16) | (GLOBAL_LO_TEMPO as u32);
pub const LINK_TARGET_MASTER_VOL: u32 =
    ((GLOBAL_HI_BASE as u32) << 16) | (GLOBAL_LO_MASTER_VOL as u32);

/// Build a canonical FL packed target ID for a Channel Rack parameter (`lo = 0` Vol, `1` Pan, `2` Mute).
pub const fn pack_channel_param(channel_index: usize, lo: u16) -> u32 {
    (((channel_index as u32) << 6) << 16) | (lo as u32)
}

/// Build a canonical FL packed target ID for a Mixer insert parameter (`hi_base = 0x2000` or `0x7000`).
pub const fn pack_mixer_param(hi_base: u16, insert_index: usize, fx_slot: usize, lo: u16) -> u32 {
    let hi = (hi_base as u32) + ((insert_index as u32) << 6) + ((fx_slot as u32) & 0x3F);
    (hi << 16) | (lo as u32)
}

/// Decode `EV_AUTOMATION_CHANNELS` (234) / `EV_AUTOMATION_DATA` (223) payload into envelope points.
///
/// Real FL Studio `ev 234` layout:
/// - 21-byte header: `[version: u32][64: u32][flags: u8][u32][u32][point_count: u32 @ offset 17]`
/// - `point_count` records of 24 bytes each starting at offset 21:
///   `[0..8] delta_beats: f64`, `[8..16] value: f64`, `[16..20] tension: f32`, `[20] curve mode`,
///   `[23] tension sign` (`0` on the first point, then `1` / `2` / `0xFF` for positive / zero /
///   negative). Mode and tension describe the segment that ends at the point.
/// - Followed by a 112-byte envelope footer (LFO/channel metadata).
pub fn decode_automation_data(bytes: &[u8]) -> Option<RawFlpAutomationData> {
    if bytes.len() < 21 + AUTO_POINT_SIZE {
        return None;
    }
    let point_count = parse_point_count(bytes)?;
    let body = bytes.get(21..)?;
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
        if !delta.is_finite() || !value.is_finite() {
            continue;
        }
        if (0.0..1_000_000.0).contains(&delta) && (acc_beats + delta) < 1_000_000.0 {
            acc_beats += delta;
        } else if delta < 0.0 {
            continue;
        } else {
            break;
        }
        points.push(RawFlpAutomationPoint {
            beat_offset: acc_beats,
            value: value.clamp(0.0, 1.0),
            tension: if tension.is_finite() {
                tension.clamp(-1.0, 1.0)
            } else {
                0.0
            },
            mode: rec[20],
        });
    }
    if points.is_empty() {
        return None;
    }
    Some(RawFlpAutomationData { points })
}

fn parse_point_count(bytes: &[u8]) -> Option<u32> {
    // Real FL Studio 9..26 `ev 234` 21-byte header:
    // `[version: u32][64: u32][u8][u32][u32][point_count: u32 @ offset 17]`
    if bytes.len() >= 21 + AUTO_POINT_SIZE {
        let count21 = u32::from_le_bytes([bytes[17], bytes[18], bytes[19], bytes[20]]);
        let needed = (count21 as usize).checked_mul(AUTO_POINT_SIZE)?;
        let required = 21usize.checked_add(needed)?;
        if count21 > 0 && count21 <= 100_000 && bytes.len() >= required {
            // Sanity-check the first point's delta and value to guard against false positives.
            let d0 = f64::from_le_bytes(bytes[21..29].try_into().ok()?);
            let v0 = f64::from_le_bytes(bytes[29..37].try_into().ok()?);
            if d0.is_finite()
                && (0.0..1_000_000.0).contains(&d0)
                && v0.is_finite()
                && (-1.0..=2.0).contains(&v0)
            {
                return Some(count21);
            }
        }
    }
    None
}

/// Read the tempo FL resets to when the song starts from `EV_INIT_CONTROLS` (216): 12-byte records
/// `[position: u32][param_id: u32][value: u32]`, with the tempo in thousandths of a BPM.
pub fn decode_initial_tempo(bytes: &[u8]) -> Option<f64> {
    bytes
        .chunks_exact(INIT_CONTROL_RECORD_SIZE)
        .find_map(|rec| {
            let position = u32::from_le_bytes([rec[0], rec[1], rec[2], rec[3]]);
            let param_id = u32::from_le_bytes([rec[4], rec[5], rec[6], rec[7]]);
            let value = u32::from_le_bytes([rec[8], rec[9], rec[10], rec[11]]);
            (position == 0 && param_id == LINK_TARGET_TEMPO && value > 0)
                .then(|| f64::from(value) / 1000.0)
        })
}

/// Decode a single `EV_AUTOMATION_LINK` (227) 20-byte remote-control record:
/// `[0..2] u16`, `[2..4] channel_index: u16`, `[4..8] u32`, `[8..12] param_id: u32`, `[12..20] flags`.
pub fn decode_automation_links(bytes: &[u8]) -> Vec<RawFlpAutomationLink> {
    let mut links = Vec::new();
    for rec in bytes.chunks_exact(AUTO_LINK_RECORD_SIZE) {
        let channel_index = u16::from_le_bytes([rec[2], rec[3]]) as usize;
        let param_id = u32::from_le_bytes([rec[8], rec[9], rec[10], rec[11]]);
        links.push(RawFlpAutomationLink {
            channel_index,
            param_id,
        });
    }
    links
}

/// Map an FL curve mode byte + tension to the normalized IR curve mode.
/// Returns `(curve_mode, approximated)` where `approximated` is true for specialized FL shapes
/// (Stairs/Wave/Pulse/DoubleCurve) downgraded to linear/smooth/tension.
pub fn map_curve_mode(mode: u8, tension: f32) -> (ImportedCurveMode, bool) {
    match mode {
        // 0 = single curve, 1 = double curve, 2 = hold, 10 = smooth.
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
    let hi = (link.param_id >> 16) as u16;
    let lo = (link.param_id & 0xFFFF) as u16;

    if hi == GLOBAL_HI_BASE {
        return match lo {
            GLOBAL_LO_TEMPO => ImportedAutomationTarget::ProjectTempo,
            GLOBAL_LO_MASTER_VOL => ImportedAutomationTarget::MixerLevel(0),
            other => ImportedAutomationTarget::Unresolved(format!("flp.global(0x{other:04x})")),
        };
    }

    if let Some((insert_idx, fx_slot)) = decode_mixer_hi(hi) {
        if fx_slot == 0 {
            return match lo {
                MIXER_LO_VOLUME => ImportedAutomationTarget::MixerLevel(insert_idx),
                MIXER_LO_PAN => ImportedAutomationTarget::MixerBalance(insert_idx),
                other => decode_send_destination(other).map_or_else(
                    || {
                        ImportedAutomationTarget::Unresolved(format!(
                            "flp.mixer[{insert_idx}].param(0x{other:04x})"
                        ))
                    },
                    |target_bus| ImportedAutomationTarget::MixerSend {
                        source_bus: insert_idx,
                        target_bus,
                    },
                ),
            };
        }
        return ImportedAutomationTarget::Unresolved(format!(
            "flp.mixer[{insert_idx}].fx[{fx_slot}].param(0x{lo:04x})"
        ));
    }

    // Channel Rack parameter space (`hi < 0x2000`, stride `0x40` per channel index).
    if hi < 0x2000 && (hi & 0x3F) == 0 {
        let ch_idx = (hi >> 6) as usize;
        return match lo {
            0x0000 => ImportedAutomationTarget::ChannelLevel(ch_idx),
            0x0001 => ImportedAutomationTarget::ChannelPan(ch_idx),
            0x0002 => ImportedAutomationTarget::ChannelMute(ch_idx),
            other => ImportedAutomationTarget::Unresolved(format!(
                "flp.channel[{ch_idx}].param(0x{other:04x})"
            )),
        };
    }

    ImportedAutomationTarget::Unresolved(format!("flp.param(0x{:08x})", link.param_id))
}
