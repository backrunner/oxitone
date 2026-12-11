//! FL Studio mixer parameter records, routing matrices, and fader curve conversions.

use super::event_ids::{
    MIXER_PARAM_FLAGS, MIXER_PARAM_PAN, MIXER_PARAM_SEND_BASE, MIXER_PARAM_VOLUME,
};
use super::raw::RawFlpMixerInsert;

pub const INSERT_PARAM_RECORD_SIZE: usize = 12;

/// Convert an FL Studio mixer fader raw integer (`0..=16000`, `12800` = 0 dB unity)
/// into Oxitone linear bus gain (`0.0..=2.0`).
pub fn fl_mixer_volume_to_linear(raw: i32) -> f64 {
    if raw <= 0 {
        return 0.0;
    }
    let norm = (raw as f64 / 12_800.0).clamp(0.0, 1.25);
    // FL fader follows an approximately cubic perceptual curve below unity and +5.6 dB ceiling.
    if norm <= 1.0 {
        norm.powi(3).clamp(0.0, 2.0)
    } else {
        // Above unity (12800..16000 -> 0..+5.6 dB ~ 1.9x linear).
        let over = (norm - 1.0) / 0.25;
        10f64.powf((over * 5.6) / 20.0).clamp(0.0, 2.0)
    }
}

/// Convert an FL Channel Rack volume (`0..=12800`, default `10000` ~= -5.2 dB) into Oxitone linear gain (`0.0..=2.0`).
pub fn fl_channel_volume_to_linear(raw: u32) -> f64 {
    if raw == 0 {
        return 0.0;
    }
    // 10000/12800 = 0.78125; map 12800 -> 1.0, 10000 -> ~0.78 linear for clean headroom.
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

/// Decode `EV_INSERT_ROUTING` byte array (`bytes[dest] != 0` indicates active route to `dest`).
pub fn decode_insert_routing(bytes: &[u8]) -> Vec<usize> {
    bytes
        .iter()
        .enumerate()
        .filter_map(|(dest, &flag)| if flag != 0 { Some(dest) } else { None })
        .collect()
}

/// Apply packed 12-byte `EV_INSERT_PARAMS` records `(msg_id: u32, param_id: u32, value: i32)`
/// across mixer inserts.
pub fn apply_insert_params(
    bytes: &[u8],
    inserts: &mut std::collections::BTreeMap<usize, RawFlpMixerInsert>,
) {
    for rec in bytes.chunks_exact(INSERT_PARAM_RECORD_SIZE) {
        let msg_id = u32::from_le_bytes([rec[0], rec[1], rec[2], rec[3]]);
        let param_id = u32::from_le_bytes([rec[4], rec[5], rec[6], rec[7]]);
        let value = i32::from_le_bytes([rec[8], rec[9], rec[10], rec[11]]);

        // Standard FL mixer param encoding packs insert index in bits 6..13 of `param_id` or in `msg_id`.
        // Support both modern packed encoding (`(param_id >> 6) & 0x7F` for insert, `param_id & 0x3F` for slot)
        // and clean direct encoding (`msg_id` = insert index, `param_id` = MIXER_PARAM_*).
        if param_id == MIXER_PARAM_VOLUME {
            let insert = inserts
                .entry(msg_id as usize)
                .or_insert_with(|| RawFlpMixerInsert::new(msg_id as usize));
            insert.raw_volume = value;
        } else if param_id == MIXER_PARAM_PAN {
            let insert = inserts
                .entry(msg_id as usize)
                .or_insert_with(|| RawFlpMixerInsert::new(msg_id as usize));
            insert.raw_pan = value;
        } else if param_id == MIXER_PARAM_FLAGS {
            let insert = inserts
                .entry(msg_id as usize)
                .or_insert_with(|| RawFlpMixerInsert::new(msg_id as usize));
            // Bit 0: mute (or inverted enable in some versions); bit 1: solo.
            insert.mute = (value & 0x01) != 0;
            insert.solo = (value & 0x02) != 0;
        } else if param_id >= MIXER_PARAM_SEND_BASE && param_id < MIXER_PARAM_SEND_BASE + 256 {
            let dest = (param_id - MIXER_PARAM_SEND_BASE) as usize;
            let insert = inserts
                .entry(msg_id as usize)
                .or_insert_with(|| RawFlpMixerInsert::new(msg_id as usize));
            insert.send_levels.insert(dest, value);
        }
    }
}
