//! FL Studio mixer parameter records (`EV_INIT_EVENTS` 225), insert flags (`EV_INSERT_FLAGS` 236),
//! routing matrices (`EV_INSERT_ROUTING` 235), and fader curve conversions.

use std::collections::BTreeMap;

use super::event_ids::{
    INSERT_FLAG_ENABLED, INSERT_FLAG_FX_ENABLED, MIXER_HI_BASE_FL20, MIXER_HI_BASE_FL25,
    MIXER_HI_END_FL20, MIXER_LO_FX_ENABLED, MIXER_LO_FX_MIX, MIXER_LO_PAN, MIXER_LO_SEND_BASE,
    MIXER_LO_SEND_END, MIXER_LO_STEREO_SEP, MIXER_LO_VOLUME,
};
use super::raw::RawFlpMixerInsert;

pub const INIT_EVENT_RECORD_SIZE: usize = 12;

/// Convert an FL Studio mixer fader raw integer (`0..=16000`, `12800` = 0 dB unity)
/// into Oxitone linear bus gain (`0.0..=2.0`).
pub fn fl_mixer_volume_to_linear(raw: i32) -> f64 {
    if raw <= 0 {
        return 0.0;
    }
    let norm = (raw as f64 / 12_800.0).clamp(0.0, 1.25);
    if norm <= 1.0 {
        norm.powi(3).clamp(0.0, 2.0)
    } else {
        let over = (norm - 1.0) / 0.25;
        10f64.powf((over * 5.6) / 20.0).clamp(0.0, 2.0)
    }
}

/// Convert an FL Channel Rack volume (`0..=12800`, default `10000` ~= -5.2 dB) into Oxitone linear gain (`0.0..=2.0`).
pub fn fl_channel_volume_to_linear(raw: u32) -> f64 {
    if raw == 0 {
        return 0.0;
    }
    (raw as f64 / 12_800.0).clamp(0.0, 2.0)
}

/// Convert an FL Channel Rack pan (`0..=12800`, center `6400`) to Oxitone bipolar pan (`-1.0..=1.0`).
pub fn fl_channel_pan_to_bipolar(raw: u32) -> f64 {
    ((raw as f64 - 6_400.0) / 6_400.0).clamp(-1.0, 1.0)
}

/// Convert an FL Mixer pan (`-6400..=6400`, center `0`) to Oxitone balance (`-1.0..=1.0`).
pub fn fl_mixer_pan_to_bipolar(raw: i32) -> f64 {
    (raw as f64 / 6_400.0).clamp(-1.0, 1.0)
}

/// Convert an FL Mixer send knob raw integer (`0..=16000`, `12800` = 100% unity) into Oxitone send ratio (`0.0..=1.0`).
pub fn fl_send_level_to_ratio(raw: i32) -> f64 {
    if raw <= 0 {
        return 0.0;
    }
    (raw as f64 / 12_800.0).clamp(0.0, 1.0)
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
            send_lo
                if fx_slot == 0 && (MIXER_LO_SEND_BASE..MIXER_LO_SEND_END).contains(&send_lo) =>
            {
                let dest = usize::from(send_lo - MIXER_LO_SEND_BASE);
                insert.send_levels.insert(dest, value);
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
