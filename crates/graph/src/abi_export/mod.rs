//! Control-thread bridge exporting any [`Plugin`] implementation as a compliant
//! C ABI 1.0 [`OxiPluginEntryV1`] with zero heap allocations on realtime paths.

mod control;
mod trampolines;
mod validate;

use std::ffi::{c_char, CString};
use std::mem::size_of;
use std::ptr;
use std::sync::{Arc, OnceLock};

use oxitone_core::wire::{ParameterMapping, ParameterRate, ParameterSmoothing, ParameterUnit};
use oxitone_plugin::abi::*;

use crate::abi::Plugin;
use crate::descriptor::{ChannelLayout, PluginKind};

pub(super) struct ExportedState {
    pub factory: Arc<dyn Plugin>,
    pub param_ids: Vec<String>,
    pub input_count: usize,
    pub output_count: usize,
    pub entry: &'static OxiPluginEntryV1,
}

// SAFETY: `ExportedState` owns immutable `'static` C tables and an `Arc<dyn Plugin>`.
unsafe impl Send for ExportedState {}
unsafe impl Sync for ExportedState {}

pub(super) static EXPORTED_SINGLETON: OnceLock<&'static ExportedState> = OnceLock::new();

/// Export a single process-wide plugin factory as a static C ABI 1.0 entry.
/// Designed for standalone single-plugin `.oxp` cdylibs (`oxitone_plugin_entry_v1`).
pub fn export_singleton_entry(
    build: fn() -> Arc<dyn Plugin>,
    min_host_version: &str,
    standalone_version: &str,
) -> *const OxiPluginEntryV1 {
    let state = EXPORTED_SINGLETON.get_or_init(|| {
        Box::leak(Box::new(build_exported_state(
            build(),
            min_host_version,
            standalone_version,
        )))
    });
    state.entry as *const OxiPluginEntryV1
}

fn intern_static(s: &str) -> *const c_char {
    CString::new(s)
        .expect("descriptor strings have no NUL")
        .into_raw()
        .cast_const()
}

fn build_exported_state(
    factory: Arc<dyn Plugin>,
    min_host_version: &str,
    standalone_version: &str,
) -> ExportedState {
    let desc = factory.descriptor().clone();
    let plugin_id = intern_static(&desc.plugin_id);
    let plugin_version = intern_static(standalone_version);
    let min_host = intern_static(min_host_version);
    let state_schema = desc
        .state_schema
        .as_ref()
        .map_or(ptr::null(), |s| intern_static(s.as_str()));
    let param_ids: Vec<String> = desc.parameters.iter().map(|p| p.id.clone()).collect();
    let params: &'static [OxiParamSpecV1] = Box::leak(
        desc.parameters
            .iter()
            .map(|p| OxiParamSpecV1 {
                id: intern_static(&p.id),
                label: intern_static(&p.label),
                unit: match p.unit {
                    ParameterUnit::Normalized => OXI_NORMALIZED,
                    ParameterUnit::Db => OXI_DB,
                    ParameterUnit::Hz => OXI_HZ,
                    ParameterUnit::Semitones => OXI_SEMITONES,
                    ParameterUnit::Seconds => OXI_SECONDS,
                    ParameterUnit::Beats => OXI_BEATS,
                    ParameterUnit::Enum => OXI_ENUM,
                },
                min: p.min,
                max: p.max,
                default_value: p.default,
                smoothing: match p.smoothing {
                    ParameterSmoothing::None => OXI_SMOOTH_NONE,
                    ParameterSmoothing::Linear => OXI_SMOOTH_LINEAR,
                    ParameterSmoothing::OnePole => OXI_SMOOTH_ONE_POLE,
                },
                rate: match p.rate {
                    ParameterRate::Control => OXI_CONTROL_RATE,
                    ParameterRate::Audio => OXI_AUDIO_RATE,
                },
                automation: u8::from(p.automation.unwrap_or(false)),
                mapping: match p.mapping {
                    None => OXI_MAP_DEFAULT,
                    Some(ParameterMapping::Linear) => OXI_MAP_LINEAR,
                    Some(ParameterMapping::Log) => OXI_MAP_LOG,
                    Some(ParameterMapping::Bipolar) => OXI_MAP_BIPOLAR,
                    Some(ParameterMapping::Enum) => OXI_MAP_ENUM,
                },
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let resources: &'static [OxiResourceSlotSpecV1] = Box::leak(
        desc.resources
            .iter()
            .map(|r| OxiResourceSlotSpecV1 {
                id: intern_static(&r.id),
                kind: r.kind as u32,
                required: u8::from(r.required),
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let mut caps = desc.capabilities;
    if desc.state_schema.is_some() {
        caps.supports_state = true;
    }
    if !desc.resources.is_empty() || caps.dynamic_resources {
        caps.supports_resources = true;
    }
    let descriptor: &'static OxiPluginDescriptorV1 = Box::leak(Box::new(OxiPluginDescriptorV1 {
        abi_major: ABI_MAJOR,
        abi_minor: ABI_MINOR,
        struct_size: size_of::<OxiPluginDescriptorV1>() as u32,
        plugin_id,
        plugin_version,
        kind: match desc.kind {
            PluginKind::Instrument => OXI_INSTRUMENT,
            PluginKind::Effect => OXI_EFFECT,
        },
        input_layout: match desc.input_layout {
            ChannelLayout::None => OXI_NONE,
            ChannelLayout::Mono => OXI_MONO,
            ChannelLayout::Stereo => OXI_STEREO,
        },
        output_layout: match desc.output_layout {
            ChannelLayout::None => OXI_NONE,
            ChannelLayout::Mono => OXI_MONO,
            ChannelLayout::Stereo => OXI_STEREO,
        },
        capabilities: caps.to_bits(),
        params: if params.is_empty() {
            ptr::null()
        } else {
            params.as_ptr()
        },
        param_count: params.len() as u32,
        resources: if resources.is_empty() {
            ptr::null()
        } else {
            resources.as_ptr()
        },
        resource_count: resources.len() as u32,
        state_schema,
        max_polyphony: desc.max_polyphony.unwrap_or(0),
    }));
    let entry: &'static OxiPluginEntryV1 = Box::leak(Box::new(OxiPluginEntryV1 {
        abi_major: ABI_MAJOR,
        abi_minor: ABI_MINOR,
        struct_size: size_of::<OxiPluginEntryV1>() as u32,
        descriptor: descriptor as *const OxiPluginDescriptorV1,
        min_host_version: min_host,
        create: Some(control::create),
        dispose: Some(trampolines::dispose),
        prepare: Some(trampolines::prepare),
        process: Some(trampolines::process),
        reset: Some(trampolines::reset),
        tail_frames: Some(trampolines::tail_frames),
        latency_frames: Some(trampolines::latency_frames),
        validate_config: Some(validate::validate_config),
        migrate_config: None,
        sync_lookahead_frames: Some(trampolines::sync_lookahead_frames),
    }));
    ExportedState {
        factory,
        param_ids,
        input_count: desc.input_layout.bus_count(),
        output_count: desc.output_layout.bus_count(),
        entry,
    }
}
