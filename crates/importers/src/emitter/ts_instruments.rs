//! TypeScript expression formatters for Oxitone built-in instruments (`sampler`, `wavetable`,
//! `additive`, `noise`, and generic `instrumentPlugin`).

use std::collections::BTreeMap;

use oxitone_core::wire::InstrumentRef;

use super::identifiers::ts_string;
use super::ts_effects::format_flat_number_object;
use crate::ir::timing::format_f64_ts;

/// Format an [`InstrumentRef`] into an idiomatic TS builder expression.
pub fn format_instrument_expr(
    inst: &InstrumentRef,
    sample_vars: &BTreeMap<String, String>,
) -> String {
    match inst.plugin_id.as_str() {
        "oxitone.sampler" => {
            if let Some(sample_id) = inst.resources.as_ref().and_then(|r| r.get("sample")) {
                if let Some(s_var) = sample_vars.get(sample_id) {
                    if let Some(&root) = inst.parameters.get("rootKey") {
                        return format!(
                            "sampler({s_var}, {{ rootKey: {} }})",
                            root.round().clamp(0.0, 127.0) as u8
                        );
                    }
                    return format!("sampler({s_var})");
                }
            }
            "wavetable({ oscA: { wave: \"triangle\" }, amp: { release: 0.12 } })".to_string()
        }
        "oxitone.wavetable" => format_wavetable_expr(&inst.parameters),
        "oxitone.additive" => format_additive_expr(&inst.parameters),
        "oxitone.noise" => format_noise_expr(&inst.parameters),
        _ => format!(
            "instrumentPlugin({}, {})",
            ts_string(&inst.plugin_id),
            format_flat_number_object(&inst.parameters)
        ),
    }
}

fn format_wavetable_expr(params: &BTreeMap<String, f64>) -> String {
    let mut top = Vec::new();
    for osc in ["oscA", "oscB", "oscC"] {
        let mut fields = Vec::new();
        if let Some(&v) = params.get(&format!("{osc}.wavetable")) {
            fields.push(format!("wave: {}", ts_string(wavetable_wave_name(v))));
        }
        for key in ["pitch", "octave", "unison", "detune", "spread", "level"] {
            if let Some(&v) = params.get(&format!("{osc}.{key}")) {
                fields.push(format!("{key}: {}", format_f64_ts(v)));
            }
        }
        if !fields.is_empty() {
            top.push(format!("{osc}: {{ {} }}", fields.join(", ")));
        }
    }
    if let Some(&v) = params.get("osc.mix") {
        top.push(format!("mix: {}", format_f64_ts(v)));
    }
    push_sub_object(&mut top, params, "sub", &["level", "octave"]);
    push_sub_object(&mut top, params, "noise", &["level"]);
    for key in ["fm", "ring"] {
        if let Some(&v) = params.get(key) {
            top.push(format!("{key}: {}", format_f64_ts(v)));
        }
    }
    push_filter_object(&mut top, params, false);
    push_renamed_object(
        &mut top,
        params,
        "filterEnv",
        "filterEnvelope",
        &["amount", "attack", "decay", "sustain", "release"],
    );
    push_sub_object(
        &mut top,
        params,
        "amp",
        &["attack", "decay", "sustain", "release"],
    );
    if let Some(&v) = params.get("voiceMode") {
        top.push(format!("voiceMode: {}", ts_string(voice_mode_name(v))));
    }
    for key in ["glide", "level", "pan"] {
        if let Some(&v) = params.get(key) {
            top.push(format!("{key}: {}", format_f64_ts(v)));
        }
    }
    if top.is_empty() {
        "wavetable()".to_string()
    } else {
        format!("wavetable({{ {} }})", top.join(", "))
    }
}

fn format_additive_expr(params: &BTreeMap<String, f64>) -> String {
    let mut top = Vec::new();
    for key in [
        "partials",
        "rolloff",
        "evenOdd",
        "fundamental",
        "stretch",
        "phaseSpread",
        "comb",
        "harmonicDecay",
        "shimmer",
        "spread",
        "level",
        "pan",
    ] {
        if let Some(&v) = params.get(key) {
            top.push(format!("{key}: {}", format_f64_ts(v)));
        }
    }
    push_sub_object(
        &mut top,
        params,
        "amp",
        &["attack", "decay", "sustain", "release"],
    );
    if let Some(&v) = params.get("voiceMode") {
        top.push(format!("voiceMode: {}", ts_string(voice_mode_name(v))));
    }
    if top.is_empty() {
        "additive()".to_string()
    } else {
        format!("additive({{ {} }})", top.join(", "))
    }
}

fn format_noise_expr(params: &BTreeMap<String, f64>) -> String {
    let mut top = Vec::new();
    if let Some(&v) = params.get("color") {
        let name = match v.round() as i32 {
            1 => "pink",
            2 => "brown",
            3 => "blue",
            4 => "violet",
            5 => "crackle",
            _ => "white",
        };
        top.push(format!("color: {}", ts_string(name)));
    }
    push_filter_object(&mut top, params, true);
    push_sub_object(
        &mut top,
        params,
        "amp",
        &["attack", "decay", "sustain", "release"],
    );
    for key in ["density", "width", "level", "pan"] {
        if let Some(&v) = params.get(key) {
            top.push(format!("{key}: {}", format_f64_ts(v)));
        }
    }
    if top.is_empty() {
        "noise()".to_string()
    } else {
        format!("noise({{ {} }})", top.join(", "))
    }
}

fn push_sub_object(
    out: &mut Vec<String>,
    params: &BTreeMap<String, f64>,
    prefix: &str,
    keys: &[&str],
) {
    push_renamed_object(out, params, prefix, prefix, keys);
}

fn push_renamed_object(
    out: &mut Vec<String>,
    params: &BTreeMap<String, f64>,
    src_prefix: &str,
    ts_name: &str,
    keys: &[&str],
) {
    let mut fields = Vec::new();
    for key in keys {
        if let Some(&v) = params.get(&format!("{src_prefix}.{key}")) {
            fields.push(format!("{key}: {}", format_f64_ts(v)));
        }
    }
    if !fields.is_empty() {
        out.push(format!("{ts_name}: {{ {} }}", fields.join(", ")));
    }
}

fn push_filter_object(out: &mut Vec<String>, params: &BTreeMap<String, f64>, allow_low_cut: bool) {
    let mut fields = Vec::new();
    if let Some(&v) = params.get("filter.type") {
        let name = match v.round() as i32 {
            1 => "highpass",
            2 => "bandpass",
            3 => "off",
            _ => "lowpass",
        };
        fields.push(format!("type: {}", ts_string(name)));
    }
    let keys: &[&str] = if allow_low_cut {
        &["cutoff", "resonance", "lowCutHz"]
    } else {
        &["cutoff", "resonance"]
    };
    for key in keys {
        if let Some(&v) = params.get(&format!("filter.{key}")) {
            fields.push(format!("{key}: {}", format_f64_ts(v)));
        }
    }
    if !fields.is_empty() {
        out.push(format!("filter: {{ {} }}", fields.join(", ")));
    }
}

fn wavetable_wave_name(idx: f64) -> &'static str {
    match idx.round() as i32 {
        0 => "sine",
        1 => "saw",
        2 => "square",
        4 => "organ",
        5 => "glass",
        _ => "triangle",
    }
}

fn voice_mode_name(idx: f64) -> &'static str {
    match idx.round() as i32 {
        1 => "mono",
        2 => "legato",
        _ => "poly",
    }
}
