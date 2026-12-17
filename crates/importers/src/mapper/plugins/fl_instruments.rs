//! FL Studio built-in generator dispatch table and role-aware Oxitone OXP instrument presets.

use std::collections::BTreeMap;

use oxitone_core::wire::InstrumentRef;

use super::fl_instrument_decoders::{
    decode_3x_osc, decode_boobass, decode_fruit_kick, decode_plucked, make_inst, preset_boobass,
    preset_pluck,
};
use crate::ir::ImportedChannel;

/// Fidelity tier achieved when translating a source instrument into an Oxitone OXP plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstrumentMappingFidelity {
    Exact,
    Approximated,
    Placeholder,
}

/// Mapped Oxitone OXP instrument plus fidelity and human comment label.
#[derive(Debug, Clone)]
pub struct FlInstrumentMapping {
    pub instrument: InstrumentRef,
    pub fidelity: InstrumentMappingFidelity,
    pub comment: String,
}

/// Map an FL Studio synth/generator channel into an Oxitone built-in OXP [`InstrumentRef`].
pub fn map_fl_instrument(ch: &ImportedChannel) -> FlInstrumentMapping {
    let raw_name = ch
        .external_plugin
        .as_ref()
        .and_then(|e| e.name.as_deref())
        .or(ch.plugin_name.as_deref())
        .unwrap_or("Generator");
    let key = ch
        .plugin_name
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let state = ch.raw_plugin_state.as_deref();

    match key.as_str() {
        "3x osc" => state
            .and_then(decode_3x_osc)
            .map(|inst| FlInstrumentMapping {
                instrument: inst,
                fidelity: InstrumentMappingFidelity::Exact,
                comment: "Mapped from FL Studio 3x Osc (3-oscillator wavetable parameters decoded)"
                    .to_string(),
            })
            .unwrap_or_else(|| FlInstrumentMapping {
                instrument: preset_wavetable(1.0, 0.0, 0.12, 8000.0),
                fidelity: InstrumentMappingFidelity::Approximated,
                comment: "Mapped from FL Studio 3x Osc (default 3-oscillator preset)".to_string(),
            }),
        "boobass" => match state.and_then(decode_boobass) {
            Some(instrument) => FlInstrumentMapping {
                instrument,
                fidelity: InstrumentMappingFidelity::Exact,
                comment: "Mapped from FL Studio BooBass".to_string(),
            },
            None => FlInstrumentMapping {
                instrument: preset_boobass(0.5, 0.5, 0.5),
                fidelity: InstrumentMappingFidelity::Approximated,
                comment: "Mapped from FL Studio BooBass (default preset)".to_string(),
            },
        },
        "fruit kick" => match state.and_then(decode_fruit_kick) {
            Some(instrument) => FlInstrumentMapping {
                instrument,
                fidelity: InstrumentMappingFidelity::Exact,
                comment: "Mapped from FL Studio Fruit Kick".to_string(),
            },
            None => FlInstrumentMapping {
                instrument: preset_kick_synth(),
                fidelity: InstrumentMappingFidelity::Approximated,
                comment: "Mapped from FL Studio Fruit Kick (default preset)".to_string(),
            },
        },
        "plucked!" => match state.and_then(decode_plucked) {
            Some(instrument) => FlInstrumentMapping {
                instrument,
                fidelity: InstrumentMappingFidelity::Exact,
                comment: "Mapped from FL Studio Plucked!".to_string(),
            },
            None => FlInstrumentMapping {
                instrument: preset_pluck(0.45, 0.5),
                fidelity: InstrumentMappingFidelity::Approximated,
                comment: "Mapped from FL Studio Plucked! (default preset)".to_string(),
            },
        },
        "fl keys" => FlInstrumentMapping {
            instrument: preset_keys(),
            fidelity: InstrumentMappingFidelity::Approximated,
            comment: "Approximated FL Keys on oxitone.wavetable".to_string(),
        },
        "fruity dx10" => FlInstrumentMapping {
            instrument: preset_fm_synth(),
            fidelity: InstrumentMappingFidelity::Approximated,
            comment: "Approximated Fruity DX10 FM synth on oxitone.wavetable".to_string(),
        },
        "harmor" | "harmless" | "ogun" | "morphine" | "autogun" => FlInstrumentMapping {
            instrument: preset_additive(),
            fidelity: InstrumentMappingFidelity::Approximated,
            comment: format!("Approximated FL additive synth {raw_name:?} on oxitone.additive"),
        },
        "sytrus" | "sawer" | "simsynth" | "wasp" | "wasp xt" | "poizone" | "toxic biohazard"
        | "gms" | "flex" | "sakura" | "fl slayer" | "kepler" => FlInstrumentMapping {
            instrument: role_heuristic_wavetable(&ch.name),
            fidelity: InstrumentMappingFidelity::Approximated,
            comment: format!("Approximated FL synth {raw_name:?} on oxitone.wavetable"),
        },
        "fruity wrapper" => FlInstrumentMapping {
            instrument: role_heuristic_wavetable(&ch.name),
            fidelity: InstrumentMappingFidelity::Approximated,
            comment: format!("Portable OXP fallback for wrapped plugin {raw_name:?}"),
        },
        _ => FlInstrumentMapping {
            instrument: placeholder_wavetable(),
            fidelity: InstrumentMappingFidelity::Placeholder,
            comment: format!("Placeholder wavetable for source instrument {raw_name:?}"),
        },
    }
}

pub fn placeholder_wavetable() -> InstrumentRef {
    preset_wavetable(3.0, 0.0, 0.12, 18_000.0)
}

fn preset_kick_synth() -> InstrumentRef {
    let mut p = BTreeMap::new();
    p.insert("oscA.wavetable".into(), 0.0);
    p.insert("oscA.octave".into(), -2.0);
    p.insert("amp.decay".into(), 0.25);
    p.insert("amp.sustain".into(), 0.0);
    p.insert("amp.release".into(), 0.04);
    p.insert("voiceMode".into(), 1.0);
    make_inst("oxitone.wavetable", p)
}

fn preset_keys() -> InstrumentRef {
    let mut p = BTreeMap::new();
    p.insert("oscA.wavetable".into(), 3.0);
    p.insert("oscB.wavetable".into(), 5.0);
    p.insert("osc.mix".into(), 0.25);
    p.insert("filter.cutoff".into(), 4200.0);
    p.insert("amp.attack".into(), 0.004);
    p.insert("amp.decay".into(), 0.7);
    p.insert("amp.sustain".into(), 0.35);
    p.insert("amp.release".into(), 0.25);
    make_inst("oxitone.wavetable", p)
}

fn preset_fm_synth() -> InstrumentRef {
    let mut p = BTreeMap::new();
    p.insert("oscA.wavetable".into(), 0.0);
    p.insert("oscB.wavetable".into(), 0.0);
    p.insert("oscB.pitch".into(), 12.0);
    p.insert("fm".into(), 0.35);
    p.insert("amp.decay".into(), 0.35);
    p.insert("amp.sustain".into(), 0.4);
    p.insert("amp.release".into(), 0.18);
    make_inst("oxitone.wavetable", p)
}

fn preset_additive() -> InstrumentRef {
    let mut p = BTreeMap::new();
    p.insert("partials".into(), 24.0);
    p.insert("amp.release".into(), 0.16);
    make_inst("oxitone.additive", p)
}

fn role_heuristic_wavetable(channel_name: &str) -> InstrumentRef {
    let lower = channel_name.to_ascii_lowercase();
    if lower.contains("bass") || lower.contains("sub") || lower.contains("808") {
        preset_boobass(0.7, 0.4, 0.3)
    } else if lower.contains("pluck") || lower.contains("arp") || lower.contains("guitar") {
        preset_pluck(0.45, 0.55)
    } else if lower.contains("pad") || lower.contains("string") || lower.contains("choir") {
        let mut p = BTreeMap::new();
        p.insert("oscA.wavetable".into(), 1.0);
        p.insert("oscA.unison".into(), 5.0);
        p.insert("oscA.detune".into(), 16.0);
        p.insert("filter.cutoff".into(), 2400.0);
        p.insert("amp.attack".into(), 0.25);
        p.insert("amp.sustain".into(), 0.85);
        p.insert("amp.release".into(), 0.65);
        make_inst("oxitone.wavetable", p)
    } else if lower.contains("piano") || lower.contains("key") || lower.contains("ep") {
        preset_keys()
    } else if lower.contains("lead") || lower.contains("saw") || lower.contains("synth") {
        let mut p = BTreeMap::new();
        p.insert("oscA.wavetable".into(), 1.0);
        p.insert("oscA.unison".into(), 3.0);
        p.insert("oscA.detune".into(), 12.0);
        p.insert("filter.cutoff".into(), 7500.0);
        p.insert("amp.release".into(), 0.14);
        make_inst("oxitone.wavetable", p)
    } else if lower.contains("pulse") || lower.contains("square") || lower.contains("2a03") {
        preset_wavetable(2.0, 0.0, 0.05, 14_000.0)
    } else if lower.contains("noise") {
        let mut p = BTreeMap::new();
        p.insert("color".into(), 0.0);
        p.insert("amp.decay".into(), 0.12);
        p.insert("amp.sustain".into(), 0.0);
        p.insert("amp.release".into(), 0.04);
        make_inst("oxitone.noise", p)
    } else {
        placeholder_wavetable()
    }
}

fn preset_wavetable(wave: f64, pitch: f64, release: f64, cutoff: f64) -> InstrumentRef {
    let mut p = BTreeMap::new();
    p.insert("oscA.wavetable".into(), wave);
    if pitch.abs() > 1e-6 {
        p.insert("oscA.pitch".into(), pitch);
    }
    if (cutoff - 18_000.0).abs() > 1.0 {
        p.insert("filter.cutoff".into(), cutoff);
    }
    p.insert("amp.release".into(), release);
    make_inst("oxitone.wavetable", p)
}

/// Zero-latency idle synth used purely as a mixer carrier for Playlist `SampleClip`s.
pub fn audio_carrier_instrument() -> InstrumentRef {
    let mut p = BTreeMap::new();
    p.insert("level".into(), 0.0);
    make_inst("oxitone.wavetable", p)
}
