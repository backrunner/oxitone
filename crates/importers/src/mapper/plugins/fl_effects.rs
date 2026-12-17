//! FL Studio built-in effect dispatch table mapping native FX and third-party fallbacks to OXP.

use std::collections::BTreeMap;

use oxitone_core::wire::EffectRef;

use super::fl_effect_decoders::{
    decode_balance, decode_delay2, decode_fast_dist, decode_peq2, decode_reeverb2,
    decode_soft_clipper, decode_soundgoodizer, decode_stereo_enhancer, make_fx, opt_mix,
};
use crate::ir::{ImportedEffectSlot, ImportedExternalPlugin};

/// Result of translating one source effect slot into zero, one, or chained Oxitone OXP effects.
#[derive(Debug, Clone)]
pub enum FlEffectMapping {
    /// Mapped with decoded parameters (exact / high fidelity).
    Exact(Vec<EffectRef>),
    /// Mapped using a role-matched OXP preset (parameters approximated).
    Approximated(Vec<EffectRef>),
    /// Non-audio utility/note plugin intentionally omitted (informational only).
    IgnoredNonAudio,
    /// Unrecognized plugin; no OXP insert generated.
    Unmapped,
}

/// Map an FL Studio native effect slot (or third-party fallback) into Oxitone OXP [`EffectRef`]s.
pub fn map_fl_effect_slot(slot: &ImportedEffectSlot) -> FlEffectMapping {
    let key = slot.plugin_name.trim().to_ascii_lowercase();
    let state = slot.raw_state.as_deref();
    let mix = opt_mix(slot.mix);
    let bypass = if slot.bypass { Some(true) } else { None };

    match key.as_str() {
        "fruity notebook"
        | "fruity notebook 2"
        | "fruity html notebook"
        | "fruity dance"
        | "fruity peak controller"
        | "fruity formula controller"
        | "fruity x-y controller"
        | "fruity x-y-z controller"
        | "fruity send"
        | "fruity big clock"
        | "edison" => FlEffectMapping::IgnoredNonAudio,
        "fruity parametric eq 2" | "fruity parametric eq" => state
            .and_then(|s| decode_peq2(s, mix, bypass))
            .map(FlEffectMapping::Exact)
            .unwrap_or_else(|| {
                FlEffectMapping::Approximated(vec![make_fx(
                    "oxitone.eq",
                    BTreeMap::new(),
                    mix,
                    bypass,
                )])
            }),
        "fruity balance" => state
            .and_then(|s| decode_balance(s, mix, bypass))
            .map(|fx| FlEffectMapping::Exact(vec![fx]))
            .unwrap_or_else(|| {
                FlEffectMapping::Approximated(vec![make_fx(
                    "oxitone.balance",
                    BTreeMap::new(),
                    mix,
                    bypass,
                )])
            }),
        "fruity soft clipper" => state
            .and_then(|s| decode_soft_clipper(s, mix, bypass))
            .map(|fx| FlEffectMapping::Exact(vec![fx]))
            .unwrap_or_else(|| {
                let mut p = BTreeMap::new();
                p.insert("mode".into(), 0.0);
                FlEffectMapping::Approximated(vec![make_fx("oxitone.clipper", p, mix, bypass)])
            }),
        "fruity fast dist" => state
            .and_then(|s| decode_fast_dist(s, mix, bypass))
            .map(|fx| FlEffectMapping::Exact(vec![fx]))
            .unwrap_or_else(|| {
                FlEffectMapping::Approximated(vec![make_fx(
                    "oxitone.distortion",
                    BTreeMap::new(),
                    mix,
                    bypass,
                )])
            }),
        "fruity blood overdrive" | "fruity waveshaper" | "distructor" | "hardcore" => {
            let mut p = BTreeMap::new();
            p.insert("driveDb".into(), 10.0);
            p.insert("outputDb".into(), -4.0);
            FlEffectMapping::Approximated(vec![make_fx("oxitone.distortion", p, mix, bypass)])
        }
        "fruity stereo enhancer" => state
            .and_then(|s| decode_stereo_enhancer(s, mix, bypass))
            .map(|fx| FlEffectMapping::Exact(vec![fx]))
            .unwrap_or_else(|| {
                FlEffectMapping::Approximated(vec![make_fx(
                    "oxitone.balance",
                    BTreeMap::new(),
                    mix,
                    bypass,
                )])
            }),
        "fruity stereo shaper" => approx_default("oxitone.stereo-imager", mix, bypass),
        "soundgoodizer" => state
            .and_then(|s| decode_soundgoodizer(s, mix, bypass))
            .map(|fx| FlEffectMapping::Exact(vec![fx]))
            .unwrap_or_else(|| approx_default("oxitone.multiband-dynamics", mix, bypass)),
        "fruity reeverb 2" | "fruity reeverb" | "luxeverb" => state
            .and_then(|s| decode_reeverb2(s, mix, bypass))
            .map(|fx| FlEffectMapping::Exact(vec![fx]))
            .unwrap_or_else(|| approx_default("oxitone.reverb", mix, bypass)),
        "fruity convolver" => approx_default("oxitone.convolver", mix, bypass),
        "fruity delay 2" => state
            .and_then(|s| decode_delay2(s, mix, bypass))
            .map(|fx| FlEffectMapping::Exact(vec![fx]))
            .unwrap_or_else(|| approx_default("oxitone.delay", mix, bypass)),
        "fruity delay 3" | "fruity delay bank" | "fruity delay" => {
            let mut p = BTreeMap::new();
            p.insert("timeBeats".into(), 0.5);
            p.insert("feedback".into(), 0.35);
            FlEffectMapping::Approximated(vec![make_fx("oxitone.delay", p, mix, bypass)])
        }
        "fruity limiter" => {
            let mut p = BTreeMap::new();
            p.insert("ceilingDb".into(), -0.3);
            FlEffectMapping::Approximated(vec![make_fx("oxitone.limiter", p, mix, bypass)])
        }
        "fruity compressor" => approx_default("oxitone.compressor", mix, bypass),
        "fruity multiband compressor" => approx_default("oxitone.multiband-dynamics", mix, bypass),
        "maximus" => approx_default("oxitone.maximizer", mix, bypass),
        "fruity filter" | "fruity free filter" | "fruity love philter" => {
            approx_default("oxitone.filter", mix, bypass)
        }
        "fruity chorus" => approx_default("oxitone.chorus", mix, bypass),
        "fruity flanger" | "fruity flangus" => approx_default("oxitone.flanger", mix, bypass),
        "fruity phaser" => approx_default("oxitone.phaser", mix, bypass),
        "fruity panomatic" => {
            let mut p = BTreeMap::new();
            p.insert("rateBeats".into(), 2.0);
            p.insert("depth".into(), 0.5);
            FlEffectMapping::Approximated(vec![make_fx("oxitone.auto-pan", p, mix, bypass)])
        }
        "fruity squeeze" | "effector" => approx_default("oxitone.bitcrush", mix, bypass),
        "gross beat" => {
            let mut p = BTreeMap::new();
            p.insert("rateBeats".into(), 1.0);
            p.insert("lfoDepth".into(), 0.65);
            p.insert("lfoShape".into(), 0.0);
            FlEffectMapping::Approximated(vec![make_fx("oxitone.compressor", p, mix, bypass)])
        }
        "wave candy" | "fruity parametric eq 2 spectrum" | "fruity db meter" => {
            FlEffectMapping::Exact(vec![make_fx(
                "oxitone.spectrum",
                BTreeMap::new(),
                None,
                bypass,
            )])
        }
        "frequency shifter" | "fruity frequency shifter" => {
            approx_default("oxitone.frequency-shifter", mix, bypass)
        }
        "pitch shifter" => approx_default("oxitone.pitch-shifter", mix, bypass),
        "transient processor" => approx_default("oxitone.transient-shaper", mix, bypass),
        "fruity wrapper" => {
            map_external_effect_fallback(slot.external_plugin.as_ref(), mix, bypass)
        }
        _ => FlEffectMapping::Unmapped,
    }
}

/// Provide a smart portable OXP fallback for popular third-party VST effects when unavailable locally.
pub fn map_external_effect_fallback(
    ext: Option<&ImportedExternalPlugin>,
    mix: Option<f64>,
    bypass: Option<bool>,
) -> FlEffectMapping {
    let Some(name) = ext.and_then(|e| e.name.as_deref()) else {
        return FlEffectMapping::Unmapped;
    };
    let lower = name.to_ascii_lowercase();
    let plugin_id = if lower == "ott" || lower.contains("multiband") {
        "oxitone.multiband-dynamics"
    } else if lower.contains("pro-q") || lower.contains("eq") {
        "oxitone.eq"
    } else if lower.contains("pro-l") || lower.contains("limiter") || lower.contains("maximizer") {
        "oxitone.limiter"
    } else if lower.contains("pro-c") || lower.contains("comp") {
        "oxitone.compressor"
    } else if lower.contains("valhalla") || lower.contains("reverb") || lower.contains("ambience") {
        "oxitone.reverb"
    } else if lower.contains("delay") || lower.contains("echo") {
        "oxitone.delay"
    } else if lower.contains("saturat") || lower.contains("decapitator") || lower.contains("saturn")
    {
        "oxitone.saturator"
    } else if lower.contains("clip") {
        "oxitone.clipper"
    } else if lower.contains("chorus") {
        "oxitone.chorus"
    } else if lower.contains("flang") {
        "oxitone.flanger"
    } else if lower.contains("phaser") {
        "oxitone.phaser"
    } else if lower.contains("tape") || lower.contains("rc-20") {
        "oxitone.tape"
    } else if lower.contains("span") || lower.contains("oscilloscope") {
        "oxitone.spectrum"
    } else {
        return FlEffectMapping::Unmapped;
    };
    approx_default(plugin_id, mix, bypass)
}

fn approx_default(plugin_id: &str, mix: Option<f64>, bypass: Option<bool>) -> FlEffectMapping {
    FlEffectMapping::Approximated(vec![make_fx(plugin_id, BTreeMap::new(), mix, bypass)])
}
