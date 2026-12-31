//! Control-thread JSON manifest builder from static [`PluginMeta`].

use std::fmt::Write;

use crate::abi::ResourceKind;
use crate::descriptor::{ChannelLayout, PluginKind, PluginMeta};
use crate::param::{ParamMapping, ParamRate, ParamUnit, Smoothing};

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_json_f64(out: &mut String, value: f64) -> Result<(), &'static str> {
    if !value.is_finite() {
        return Err("parameter float must be finite");
    }
    if value == 0.0 {
        out.push('0');
    } else {
        let _ = write!(out, "{value}");
    }
    Ok(())
}

fn layout_str(layout: ChannelLayout) -> &'static str {
    match layout {
        ChannelLayout::None => "none",
        ChannelLayout::Mono => "mono",
        ChannelLayout::Stereo => "stereo",
    }
}

fn push_opt_bool(out: &mut String, key: &str, value: bool) {
    if value {
        let _ = write!(out, ",\"{key}\":true");
    }
}

/// Format a host `PluginManifest` JSON string from `meta` on the control thread.
pub fn manifest_json_from_meta(meta: &PluginMeta) -> Result<String, &'static str> {
    let plugin_id = meta
        .plugin_id()
        .to_str()
        .map_err(|_| "pluginId must be UTF-8")?;
    let plugin_version = meta
        .plugin_version()
        .to_str()
        .map_err(|_| "pluginVersion must be UTF-8")?;
    let min_host = meta
        .min_host_version_cstr()
        .to_str()
        .map_err(|_| "minHostVersion must be UTF-8")?;

    let mut out = String::from("{");
    out.push_str("\"pluginId\":");
    push_json_str(&mut out, plugin_id);
    out.push_str(",\"pluginVersion\":");
    push_json_str(&mut out, plugin_version);
    let _ = write!(
        out,
        ",\"abiMajor\":{},\"abiMinor\":{},\"minHostVersion\":",
        crate::abi::ABI_MAJOR,
        crate::abi::ABI_MINOR
    );
    push_json_str(&mut out, min_host);
    if let Some(max) = meta.max_host_version_exclusive {
        out.push_str(",\"maxHostVersionExclusive\":");
        push_json_str(
            &mut out,
            max.to_str()
                .map_err(|_| "maxHostVersionExclusive must be UTF-8")?,
        );
    }
    out.push_str(",\"kind\":");
    push_json_str(
        &mut out,
        match meta.kind() {
            PluginKind::Instrument => "instrument",
            PluginKind::Effect => "effect",
        },
    );
    out.push_str(",\"inputLayout\":");
    push_json_str(&mut out, layout_str(meta.input_layout()));
    out.push_str(",\"outputLayout\":");
    push_json_str(&mut out, layout_str(meta.output_layout()));
    if meta.max_polyphony_value() > 0 {
        let _ = write!(out, ",\"maxPolyphony\":{}", meta.max_polyphony_value());
    }
    let _ = write!(
        out,
        ",\"sidechainInput\":{},\"reportsTail\":{}",
        meta.has_sidechain_input(),
        meta.has_reports_tail()
    );
    push_opt_bool(&mut out, "supportsState", meta.has_supports_state());
    push_opt_bool(&mut out, "supportsResources", meta.has_supports_resources());
    push_opt_bool(&mut out, "configMigrate", meta.has_config_migrate());
    push_opt_bool(&mut out, "dynamicResources", meta.has_dynamic_resources());
    push_opt_bool(&mut out, "audioPassthrough", meta.has_audio_passthrough());
    push_opt_bool(&mut out, "audioTap", meta.has_audio_tap());
    push_opt_bool(&mut out, "uiOnlyParams", meta.has_ui_only_params());
    push_opt_bool(&mut out, "transportAware", meta.has_transport_aware());
    push_opt_bool(&mut out, "midiInput", meta.has_midi_input());
    push_opt_bool(&mut out, "midiOutput", meta.has_midi_output());
    push_opt_bool(&mut out, "preferIsolation", meta.has_prefer_isolation());
    push_opt_bool(
        &mut out,
        "initialParamsInCreate",
        meta.has_initial_params_in_create(),
    );
    if let Some(schema) = meta.state_schema_cstr() {
        let schema = schema.to_str().map_err(|_| "stateSchema must be UTF-8")?;
        out.push_str(",\"stateSchema\":");
        push_json_str(&mut out, schema);
    }
    if !meta.resources_slice().is_empty() {
        out.push_str(",\"resources\":[");
        for (idx, slot) in meta.resources_slice().iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let id = slot
                .id()
                .to_str()
                .map_err(|_| "resource id must be UTF-8")?;
            out.push_str("{\"id\":");
            push_json_str(&mut out, id);
            out.push_str(",\"kind\":");
            push_json_str(
                &mut out,
                match slot.kind() {
                    ResourceKind::SamplePcm => "samplePcm",
                    ResourceKind::OpaqueBytes => "opaqueBytes",
                },
            );
            let _ = write!(out, ",\"required\":{}}}", slot.is_required());
        }
        out.push(']');
    }
    out.push_str(",\"parameters\":[");
    for (index, param) in meta.params_slice().iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let id = param
            .id()
            .to_str()
            .map_err(|_| "parameter id must be UTF-8")?;
        let label = param
            .label()
            .to_str()
            .map_err(|_| "parameter label must be UTF-8")?;
        out.push_str("{\"id\":");
        push_json_str(&mut out, id);
        out.push_str(",\"label\":");
        push_json_str(&mut out, label);
        out.push_str(",\"unit\":");
        push_json_str(
            &mut out,
            match param.unit_kind() {
                ParamUnit::Normalized => "normalized",
                ParamUnit::Db => "db",
                ParamUnit::Hz => "hz",
                ParamUnit::Semitones => "semitones",
                ParamUnit::Seconds => "seconds",
                ParamUnit::Beats => "beats",
                ParamUnit::Enum => "enum",
            },
        );
        out.push_str(",\"min\":");
        push_json_f64(&mut out, param.min())?;
        out.push_str(",\"max\":");
        push_json_f64(&mut out, param.max())?;
        out.push_str(",\"default\":");
        push_json_f64(&mut out, param.default_value())?;
        out.push_str(",\"smoothing\":");
        push_json_str(
            &mut out,
            match param.smoothing_kind() {
                Smoothing::None => "none",
                Smoothing::Linear => "linear",
                Smoothing::OnePole => "one-pole",
            },
        );
        out.push_str(",\"rate\":");
        push_json_str(
            &mut out,
            match param.rate_kind() {
                ParamRate::Control => "control",
                ParamRate::Audio => "audio",
            },
        );
        let _ = write!(out, ",\"automation\":{}", param.is_automatable());
        match param.mapping_kind() {
            ParamMapping::Default => {}
            ParamMapping::Linear => out.push_str(",\"mapping\":\"linear\""),
            ParamMapping::Log => out.push_str(",\"mapping\":\"log\""),
            ParamMapping::Bipolar => out.push_str(",\"mapping\":\"bipolar\""),
            ParamMapping::Enum => out.push_str(",\"mapping\":\"enum\""),
        }
        out.push('}');
    }
    out.push_str("]}");
    Ok(out)
}
