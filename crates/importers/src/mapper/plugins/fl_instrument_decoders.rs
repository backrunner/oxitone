//! Clean-room binary `EV_PLUGIN_PARAMS` (213) decoders for FL Studio native generators.

use std::collections::BTreeMap;

use oxitone_core::wire::InstrumentRef;

pub(super) fn make_inst(plugin_id: &str, parameters: BTreeMap<String, f64>) -> InstrumentRef {
    InstrumentRef {
        instance_id: None,
        plugin_id: plugin_id.to_string(),
        plugin_version: "1.0.0".to_string(),
        parameters,
        resources: None,
        state: None,
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Decode `3x Osc` 92-byte parameter array (`23 x i32`) directly onto `oxitone.wavetable` A/B/C.
pub(super) fn decode_3x_osc(bytes: &[u8]) -> Option<InstrumentRef> {
    if bytes.len() < 23 * 4 {
        return None;
    }
    let r = |idx: usize| -> i32 {
        let off = idx * 4;
        i32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
    };

    let shape1 = r(1);
    let coarse1 = r(3).clamp(-24, 24);
    let detune1 = f64::from(r(6)).abs().clamp(0.0, 100.0);

    let vol2 = (f64::from(r(7).clamp(0, 128)) / 128.0).clamp(0.0, 1.0);
    let shape2 = r(8);
    let coarse2 = r(10).clamp(-24, 24);
    let detune2 = f64::from(r(13)).abs().clamp(0.0, 100.0);

    let vol3 = (f64::from(r(14).clamp(0, 128)) / 128.0).clamp(0.0, 1.0);
    let shape3 = r(15);
    let coarse3 = r(17).clamp(-24, 24);
    let detune3 = f64::from(r(20)).abs().clamp(0.0, 100.0);
    let am_osc3 = r(22) != 0;

    let mut p = BTreeMap::new();
    let mut noise_level = 0.0f64;

    if shape1 == 5 {
        noise_level = 0.6;
        p.insert("oscA.level".into(), 0.0);
    } else {
        p.insert("oscA.wavetable".into(), fl_osc_wave(shape1));
        if coarse1 != 0 {
            p.insert("oscA.pitch".into(), f64::from(coarse1));
        }
        if detune1 > 0.5 {
            p.insert("oscA.unison".into(), 2.0);
            p.insert("oscA.detune".into(), detune1);
        }
        p.insert("oscA.level".into(), 1.0);
    }

    if vol2 > 0.005 {
        if shape2 == 5 {
            noise_level = (noise_level + vol2 * 0.5).min(1.0);
        } else {
            p.insert("oscB.wavetable".into(), fl_osc_wave(shape2));
            if coarse2 != 0 {
                p.insert("oscB.pitch".into(), f64::from(coarse2));
            }
            if detune2 > 0.5 {
                p.insert("oscB.unison".into(), 2.0);
                p.insert("oscB.detune".into(), detune2);
            }
            p.insert("oscB.level".into(), round3(vol2));
            p.insert(
                "osc.mix".into(),
                round3((vol2 / (1.0 + vol2)).clamp(0.0, 1.0)),
            );
        }
    }

    if vol3 > 0.005 {
        if shape3 == 5 {
            noise_level = (noise_level + vol3 * 0.5).min(1.0);
        } else {
            p.insert("oscC.wavetable".into(), fl_osc_wave(shape3));
            if coarse3 != 0 {
                p.insert("oscC.pitch".into(), f64::from(coarse3));
            }
            if detune3 > 0.5 {
                p.insert("oscC.unison".into(), 2.0);
                p.insert("oscC.detune".into(), detune3);
            }
            p.insert("oscC.level".into(), round3(vol3));
        }
    }

    if noise_level > 0.005 {
        p.insert("noise.level".into(), round3(noise_level));
    }
    if am_osc3 {
        p.insert("ring".into(), 0.5);
    }
    p.insert("amp.release".into(), 0.08);

    Some(make_inst("oxitone.wavetable", p))
}

fn fl_osc_wave(fl_shape: i32) -> f64 {
    match fl_shape {
        0 => 0.0,
        1 => 3.0,
        2 => 2.0,
        3 | 4 => 1.0,
        _ => 3.0,
    }
}

pub(super) fn decode_boobass(bytes: &[u8]) -> Option<InstrumentRef> {
    if bytes.len() < 16 {
        return None;
    }
    let bass =
        (f64::from(i32::from_le_bytes(bytes[4..8].try_into().ok()?)) / 65_535.0).clamp(0.0, 1.0);
    let mid =
        (f64::from(i32::from_le_bytes(bytes[8..12].try_into().ok()?)) / 65_535.0).clamp(0.0, 1.0);
    let treble =
        (f64::from(i32::from_le_bytes(bytes[12..16].try_into().ok()?)) / 65_535.0).clamp(0.0, 1.0);
    Some(preset_boobass(bass, mid, treble))
}

pub(super) fn preset_boobass(bass: f64, mid: f64, treble: f64) -> InstrumentRef {
    let mut p = BTreeMap::new();
    p.insert("oscA.wavetable".into(), 3.0);
    p.insert("oscB.wavetable".into(), 1.0);
    p.insert("osc.mix".into(), round3((0.2 + mid * 0.4).clamp(0.0, 1.0)));
    p.insert(
        "sub.level".into(),
        round3((0.25 + bass * 0.55).clamp(0.0, 1.0)),
    );
    p.insert("sub.octave".into(), 0.0);
    p.insert("filter.cutoff".into(), round2(500.0 + treble * 3500.0));
    p.insert("filterEnv.amount".into(), 18.0);
    p.insert("filterEnv.decay".into(), 0.25);
    p.insert("amp.attack".into(), 0.004);
    p.insert("amp.decay".into(), 0.5);
    p.insert("amp.sustain".into(), 0.55);
    p.insert("amp.release".into(), 0.14);
    p.insert("voiceMode".into(), 1.0);
    make_inst("oxitone.wavetable", p)
}

pub(super) fn decode_fruit_kick(bytes: &[u8]) -> Option<InstrumentRef> {
    if bytes.len() < 24 {
        return None;
    }
    let amp_decay_raw = i32::from_le_bytes(bytes[12..16].try_into().ok()?).clamp(1, 256);
    let click_raw = i32::from_le_bytes(bytes[16..20].try_into().ok()?).clamp(0, 256);
    let mut p = BTreeMap::new();
    p.insert("oscA.wavetable".into(), 0.0);
    p.insert("oscA.octave".into(), -2.0);
    p.insert(
        "noise.level".into(),
        round3((f64::from(click_raw) / 512.0).clamp(0.0, 0.5)),
    );
    p.insert("filter.cutoff".into(), 420.0);
    p.insert("filterEnv.amount".into(), 36.0);
    p.insert("filterEnv.decay".into(), 0.06);
    p.insert("amp.attack".into(), 0.001);
    p.insert(
        "amp.decay".into(),
        round3((f64::from(amp_decay_raw) / 256.0 * 0.5).clamp(0.05, 0.8)),
    );
    p.insert("amp.sustain".into(), 0.0);
    p.insert("amp.release".into(), 0.04);
    p.insert("voiceMode".into(), 1.0);
    Some(make_inst("oxitone.wavetable", p))
}

pub(super) fn decode_plucked(bytes: &[u8]) -> Option<InstrumentRef> {
    if bytes.len() < 8 {
        return None;
    }
    let decay =
        (f64::from(i32::from_le_bytes(bytes[0..4].try_into().ok()?)) / 256.0).clamp(0.05, 1.0);
    let color =
        (f64::from(i32::from_le_bytes(bytes[4..8].try_into().ok()?)) / 128.0).clamp(0.0, 1.0);
    Some(preset_pluck(decay, color))
}

pub(super) fn preset_pluck(decay: f64, color: f64) -> InstrumentRef {
    let mut p = BTreeMap::new();
    p.insert("oscA.wavetable".into(), 1.0);
    p.insert("filter.cutoff".into(), round2(600.0 + color * 4500.0));
    p.insert("filterEnv.amount".into(), 28.0);
    p.insert("filterEnv.decay".into(), round3(0.08 + decay * 0.4));
    p.insert("amp.attack".into(), 0.002);
    p.insert("amp.decay".into(), round3(0.15 + decay * 0.7));
    p.insert("amp.sustain".into(), 0.0);
    p.insert("amp.release".into(), 0.12);
    make_inst("oxitone.wavetable", p)
}
