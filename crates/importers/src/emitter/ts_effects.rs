//! TypeScript expression formatters for Oxitone effects, visualizers, and `oxitone/vst3` bindings.

use std::collections::BTreeMap;

use oxitone_core::wire::EffectRef;

use super::identifiers::ts_string;
use crate::ir::timing::format_f64_ts;
use crate::mapper::plugins::vst3_resolve::MappedVst3Binding;

/// Map a built-in Oxitone effect plugin ID (`"oxitone.<slug>"`) to its TS `effect(kind, ...)` key.
/// Returns `None` for visualizers or custom OXP IDs (which use `effectPlugin(id, ...)` instead).
pub fn effect_kind_for_plugin_id(plugin_id: &str) -> Option<&'static str> {
    match plugin_id {
        "oxitone.eq" => Some("eq"),
        "oxitone.clipper" => Some("clipper"),
        "oxitone.filter" => Some("filter"),
        "oxitone.phaser" => Some("phaser"),
        "oxitone.chorus" => Some("chorus"),
        "oxitone.saturator" => Some("saturator"),
        "oxitone.utility" => Some("utility"),
        "oxitone.distortion" => Some("distortion"),
        "oxitone.multiband" => Some("multiband"),
        "oxitone.compressor" => Some("compressor"),
        "oxitone.gate" => Some("gate"),
        "oxitone.delay" => Some("delay"),
        "oxitone.reverb" => Some("reverb"),
        "oxitone.nonlinear-filter" => Some("nonlinearFilter"),
        "oxitone.compactor" => Some("compactor"),
        "oxitone.multiband-dynamics" => Some("multibandDynamics"),
        "oxitone.resonator" => Some("resonator"),
        "oxitone.frequency-shifter" => Some("frequencyShifter"),
        "oxitone.pitch-shifter" => Some("pitchShifter"),
        "oxitone.flanger" => Some("flanger"),
        "oxitone.convolver" => Some("convolver"),
        "oxitone.bitcrush" => Some("bitcrush"),
        "oxitone.spreader" => Some("spreader"),
        "oxitone.limiter" => Some("limiter"),
        "oxitone.transient-shaper" => Some("transientShaper"),
        "oxitone.maximizer" => Some("maximizer"),
        "oxitone.balance" => Some("balance"),
        "oxitone.de-esser" => Some("deEsser"),
        "oxitone.auto-pan" => Some("autoPan"),
        "oxitone.stereo-imager" => Some("stereoImager"),
        "oxitone.dynamic-eq" => Some("dynamicEq"),
        "oxitone.multiband-transient" => Some("multibandTransient"),
        "oxitone.spectral-balancer" => Some("spectralBalancer"),
        "oxitone.bus-compressor" => Some("busCompressor"),
        "oxitone.warmth" => Some("warmth"),
        "oxitone.bass-enhancer" => Some("bassEnhancer"),
        "oxitone.bass-contour" => Some("bassContour"),
        "oxitone.exciter" => Some("exciter"),
        "oxitone.tape" => Some("tape"),
        "oxitone.isolator" => Some("isolator"),
        _ => None,
    }
}

/// Format an [`EffectRef`] into an idiomatic `effect(...)` or `effectPlugin(...)` expression.
pub fn format_effect_expr(fx: &EffectRef) -> String {
    let params_obj = format_flat_number_object(&fx.parameters);
    let mut host_opts = Vec::new();
    if let Some(mix) = fx.mix {
        if (mix - 1.0).abs() > 1e-4 {
            host_opts.push(format!("mix: {}", format_f64_ts(mix)));
        }
    }
    if fx.bypass == Some(true) {
        host_opts.push("bypass: true".to_string());
    }

    if let Some(kind) = effect_kind_for_plugin_id(&fx.plugin_id) {
        if !host_opts.is_empty() {
            format!(
                "effect({}, {}, {{ {} }})",
                ts_string(kind),
                params_obj,
                host_opts.join(", ")
            )
        } else if fx.parameters.is_empty() {
            format!("effect({})", ts_string(kind))
        } else {
            format!("effect({}, {})", ts_string(kind), params_obj)
        }
    } else if !host_opts.is_empty() {
        format!(
            "effectPlugin({}, {}, {{ {} }})",
            ts_string(&fx.plugin_id),
            params_obj,
            host_opts.join(", ")
        )
    } else if fx.parameters.is_empty() {
        format!("effectPlugin({})", ts_string(&fx.plugin_id))
    } else {
        format!("effectPlugin({}, {})", ts_string(&fx.plugin_id), params_obj)
    }
}

/// Emit a `registerVst3Plugin` statement for a resolved local VST3 `(bundlePath, classId)`.
pub fn format_vst3_register_stmt(reg_var: &str, binding: &MappedVst3Binding) -> String {
    format!(
        "const {reg_var} = await registerVst3Plugin(project, {{ bundlePath: {}, classId: {} }});",
        ts_string(&binding.bundle_path),
        ts_string(&binding.class_id),
    )
}

/// Emit a `vst3Config(...)` expression (with optional state asset read & host mix/bypass).
pub fn format_vst3_config_expr(
    reg_var: &str,
    binding: &MappedVst3Binding,
    mix: Option<f64>,
    bypass: Option<bool>,
) -> String {
    let base_cfg = if let Some(rel) = &binding.state_asset_rel {
        let rel_url = format!("../{rel}");
        format!(
            "vst3Config({reg_var}, {{ configuration: {{ formatVersion: 1, classId: {}, sha256: {reg_var}.sha256, stateBase64: readFileSync(new URL({}, import.meta.url)).toString(\"base64\"), parameters: {{}} }} }})",
            ts_string(&binding.class_id),
            ts_string(&rel_url),
        )
    } else {
        format!("vst3Config({reg_var})")
    };
    let mut extras = Vec::new();
    if let Some(m) = mix {
        extras.push(format!("mix: {}", format_f64_ts(m)));
    }
    if bypass == Some(true) {
        extras.push("bypass: true".to_string());
    }
    if extras.is_empty() {
        base_cfg
    } else {
        format!("{{ ...{base_cfg}, {} }}", extras.join(", "))
    }
}

pub(crate) fn format_flat_number_object(params: &BTreeMap<String, f64>) -> String {
    if params.is_empty() {
        return "{}".to_string();
    }
    let items: Vec<String> = params
        .iter()
        .map(|(k, &v)| {
            let key = if k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                k.clone()
            } else {
                ts_string(k)
            };
            format!("{key}: {}", format_f64_ts(v))
        })
        .collect();
    format!("{{ {} }}", items.join(", "))
}
