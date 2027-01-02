//! FL Studio mixer parameter records (`EV_INIT_EVENTS` 225), insert flags (`EV_INSERT_FLAGS` 236),
//! routing matrices (`EV_INSERT_ROUTING` 235), and fader curve conversions.

use std::collections::BTreeMap;

use super::event_ids::{
    INSERT_FLAG_ENABLED, INSERT_FLAG_FX_ENABLED, MIXER_HI_BASE_FL20, MIXER_HI_BASE_FL25,
    MIXER_HI_END_FL20, MIXER_LO_FX_ENABLED, MIXER_LO_FX_MIX, MIXER_LO_PAN, MIXER_LO_SEND_BASE,
    MIXER_LO_SEND_BASE_FL25, MIXER_LO_SEND_END, MIXER_LO_SEND_END_FL25, MIXER_LO_STEREO_SEP,
    MIXER_LO_VOLUME,
};
use super::raw::RawFlpMixerInsert;
use crate::ir::FaderLaw;

pub const INIT_EVENT_RECORD_SIZE: usize = 12;

/// Raw value of a volume control at 0 dB.
const UNITY_VOLUME: f64 = 12_800.0;
/// Top of a mixer fader or send knob, as a position relative to 0 dB.
pub const MIXER_FADER_TOP: f64 = 1.25;
/// Level of FL's volume controls. Matches FL 26 renders within 0.01 dB between -31 and +5.6 dB,
/// and the -5.2 dB FL shows for a channel at its default volume.
pub const FL_FADER: FaderLaw = FaderLaw { taper: 11.0 };

/// Convert an FL Studio mixer fader raw integer (`0..=16000`, `12800` = 0 dB unity)
/// into Oxitone linear bus gain (`0.0..=2.0`).
pub fn fl_mixer_volume_to_linear(raw: i32) -> f64 {
    FL_FADER.gain((f64::from(raw) / UNITY_VOLUME).clamp(0.0, MIXER_FADER_TOP))
}

/// Convert an FL Channel Rack volume (`0..=12800`, default `10000` ~= -5.2 dB) into Oxitone linear
/// gain (`0.0..=2.0`).
pub fn fl_channel_volume_to_linear(raw: u32) -> f64 {
    FL_FADER.gain((f64::from(raw) / UNITY_VOLUME).clamp(0.0, MIXER_FADER_TOP))
}

/// Convert an FL Channel Rack pan (`0..=12800`, center `6400`) to Oxitone bipolar pan (`-1.0..=1.0`).
pub fn fl_channel_pan_to_bipolar(raw: u32) -> f64 {
    ((raw as f64 - 6_400.0) / 6_400.0).clamp(-1.0, 1.0)
}

/// Convert an FL Mixer pan (`-6400..=6400`, center `0`) to Oxitone balance (`-1.0..=1.0`).
pub fn fl_mixer_pan_to_bipolar(raw: i32) -> f64 {
    (raw as f64 / 6_400.0).clamp(-1.0, 1.0)
}

/// Convert an FL Mixer send knob raw integer (`0..=16000`, `12800` = 100% unity) into a linear
/// send gain. The knob follows the fader curve; Oxitone sends stop at unity.
pub fn fl_send_level_to_gain(raw: i32) -> f64 {
    fl_mixer_volume_to_linear(raw)
}

/// Destination insert when the low half of a packed mixer parameter ID is a send level.
pub fn decode_send_destination(lo: u16) -> Option<usize> {
    let base = if (MIXER_LO_SEND_BASE..MIXER_LO_SEND_END).contains(&lo) {
        MIXER_LO_SEND_BASE
    } else if (MIXER_LO_SEND_BASE_FL25..MIXER_LO_SEND_END_FL25).contains(&lo) {
        MIXER_LO_SEND_BASE_FL25
    } else {
        return None;
    };
    Some(usize::from(lo - base))
}

/// Decode `EV_INSERT_ROUTING` (235) byte array (`bytes[dest] != 0` indicates active route to `dest`).
pub fn decode_insert_routing(bytes: &[u8]) -> Vec<usize> {
    bytes
        .iter()
        .enumerate()
        .filter_map(|(dest, &flag)| if flag != 0 { Some(dest) } else { None })
        .collect()
}

/// Apply `EV_INSERT_FLAGS` (236) payload (`12` bytes in FL 12+, `5` bytes in FL 9) onto a mixer insert.
pub fn apply_insert_flags(bytes: &[u8], insert: &mut RawFlpMixerInsert) {
    if bytes.len() >= 8 {
        let flags = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        insert.mute = (flags & INSERT_FLAG_ENABLED) == 0;
        insert.fx_bypass_all = (flags & INSERT_FLAG_FX_ENABLED) == 0;
    } else if bytes.len() >= 5 {
        // Legacy FL 9 5-byte insert flags block: byte 4 bit 0 indicates enabled.
        let flags = bytes[4];
        insert.mute = (flags & 0x01) == 0;
    }
}

/// Decode `(insert_index, fx_slot)` from the high 16 bits of an FL packed mixer parameter ID.
/// Supports both FL 9..24 (`0x2000..0x4000`) and FL 25+ (`0x7000..`).
pub fn decode_mixer_hi(hi: u16) -> Option<(usize, usize)> {
    if (MIXER_HI_BASE_FL20..MIXER_HI_END_FL20).contains(&hi) {
        let rel = hi - MIXER_HI_BASE_FL20;
        Some(((rel >> 6) as usize, (rel & 0x3F) as usize))
    } else if hi >= MIXER_HI_BASE_FL25 {
        let rel = hi - MIXER_HI_BASE_FL25;
        Some(((rel >> 6) as usize, (rel & 0x3F) as usize))
    } else {
        None
    }
}

/// Apply packed 12-byte `EV_INIT_EVENTS` (225) records `(pos: u32, param_id: u32, value: i32)`
/// to mixer insert volumes, pans, stereo separation, send levels, and FX slot enable/mix states.
pub fn apply_init_events(bytes: &[u8], inserts: &mut BTreeMap<usize, RawFlpMixerInsert>) {
    for rec in bytes.chunks_exact(INIT_EVENT_RECORD_SIZE) {
        let param_id = u32::from_le_bytes([rec[4], rec[5], rec[6], rec[7]]);
        let value = i32::from_le_bytes([rec[8], rec[9], rec[10], rec[11]]);
        let hi = (param_id >> 16) as u16;
        let lo = (param_id & 0xFFFF) as u16;

        let Some((insert_idx, fx_slot)) = decode_mixer_hi(hi) else {
            continue;
        };

        let insert = inserts
            .entry(insert_idx)
            .or_insert_with(|| RawFlpMixerInsert::new(insert_idx));

        match lo {
            MIXER_LO_FX_ENABLED => {
                let entry = insert.fx_slot_inits.entry(fx_slot).or_insert((true, 1.0));
                entry.0 = value != 0;
            }
            MIXER_LO_FX_MIX => {
                let entry = insert.fx_slot_inits.entry(fx_slot).or_insert((true, 1.0));
                entry.1 = (value as f64 / 12_800.0).clamp(0.0, 1.0);
            }
            MIXER_LO_VOLUME if fx_slot == 0 => {
                insert.raw_volume = value;
            }
            MIXER_LO_PAN if fx_slot == 0 => {
                insert.raw_pan = value;
            }
            MIXER_LO_STEREO_SEP if fx_slot == 0 => {
                insert.raw_stereo_sep = value;
            }
            _ if fx_slot == 0 => {
                if let Some(dest) = decode_send_destination(lo) {
                    insert.send_levels.insert(dest, value);
                }
            }
            _ => {}
        }
    }
}

/// Apply deferred `fx_slot_inits` from `EV_INIT_EVENTS` onto parsed `fx_slots` after parsing finishes.
pub fn reconcile_fx_slot_states(inserts: &mut BTreeMap<usize, RawFlpMixerInsert>) {
    for insert in inserts.values_mut() {
        for fx in &mut insert.fx_slots {
            if let Some(&(enabled, mix)) = insert.fx_slot_inits.get(&fx.slot_index) {
                fx.bypass = !enabled || insert.fx_bypass_all;
                fx.mix = mix;
            } else if insert.fx_bypass_all {
                fx.bypass = true;
            }
        }
    }
}
