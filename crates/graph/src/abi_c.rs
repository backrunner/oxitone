//! C ABI 1.0 boundary types and descriptor validation.
//!
//! This module deliberately contains only POD types and control-thread
//! descriptor conversion. Loading a dynamic library and constructing an
//! instance must happen outside the audio callback.

use std::ffi::CStr;
use std::mem::size_of;
use std::os::raw::c_char;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{ParameterRate, ParameterSmoothing, ParameterSpec, ParameterUnit};
pub use oxitone_plugin::abi::{
    OxiHostCallbacksV1, OxiHostContextV1, OxiInitialParamV1, OxiNoteEventV1, OxiParamSpecV1,
    OxiParameterEventV1, OxiPluginDescriptorV1, OxiPluginEntryV1, OxiProcessContextV1,
    OxiResourceBindingV1, OxiResourceSlotSpecV1, OxiResourceViewV1, OxiStateViewV1,
    OxiTransportInfoV1, OxiValidateContextV1, ResampleTier, ResetReason, ResourceKind, ABI_MAJOR,
    ABI_MINOR, OXI_AUDIO_PASSTHROUGH, OXI_AUDIO_TAP, OXI_CONFIG_MIGRATE, OXI_DYNAMIC_RESOURCES,
    OXI_INITIAL_PARAMS_IN_CREATE, OXI_KNOWN_CAPABILITIES, OXI_MAX_DYNAMIC_RESOURCES,
    OXI_MAX_PARAMS, OXI_MAX_STATIC_RESOURCES, OXI_MIDI_IN, OXI_MIDI_OUT, OXI_PREFER_ISOLATION,
    OXI_REPORTS_TAIL, OXI_RESAMPLE_SINC256, OXI_RESAMPLE_SINC512, OXI_RESAMPLE_SINC64,
    OXI_RESET_FLUSH, OXI_RESET_LOOP, OXI_RESET_SEEK, OXI_RESOURCE_OPAQUE_BYTES,
    OXI_RESOURCE_SAMPLE_PCM, OXI_SIDECHAIN, OXI_SUPPORTS_RESOURCES, OXI_SUPPORTS_STATE,
    OXI_TRANSPORT_AWARE, OXI_UI_ONLY_PARAMS,
};

use crate::descriptor::{
    ChannelLayout, PluginCapabilities, PluginDescriptor, PluginKind, ResourceSlotDescriptor,
    StateSchemaId,
};

/// Copy a plugin string on the control thread.
///
/// # Safety
/// A non-null pointer must remain readable through its NUL terminator.
pub unsafe fn cstr(ptr: *const c_char, field: &str) -> Result<String, OxitoneError> {
    if ptr.is_null() {
        return Err(OxitoneError::new(
            codes::PLUGIN_MANIFEST_MISMATCH,
            format!("{field} is null"),
        ));
    }
    let value = unsafe { CStr::from_ptr(ptr) }.to_str().map_err(|_| {
        OxitoneError::new(
            codes::PLUGIN_MANIFEST_MISMATCH,
            format!("{field} is not UTF-8"),
        )
    })?;
    Ok(value.to_owned())
}

fn layout(value: u32) -> Result<ChannelLayout, OxitoneError> {
    match value {
        0 => Ok(ChannelLayout::None),
        1 => Ok(ChannelLayout::Mono),
        2 => Ok(ChannelLayout::Stereo),
        _ => Err(OxitoneError::new(
            codes::PLUGIN_MANIFEST_MISMATCH,
            "invalid channel layout",
        )),
    }
}

/// Convert and validate a C ABI 1.0 descriptor on the control thread.
///
/// # Safety
/// Every non-null string pointer must reference a readable NUL-terminated string.
/// `params` and `resources` must be aligned and readable for their counts until this call returns.
pub unsafe fn descriptor_from_c(
    raw: &OxiPluginDescriptorV1,
) -> Result<PluginDescriptor, OxitoneError> {
    if raw.abi_major != ABI_MAJOR {
        return Err(OxitoneError::new(
            codes::PLUGIN_ABI_MISMATCH,
            format!(
                "plugin ABI major {} is incompatible with host {ABI_MAJOR}",
                raw.abi_major
            ),
        ));
    }
    if (raw.struct_size as usize) < size_of::<OxiPluginDescriptorV1>() {
        return Err(OxitoneError::new(
            codes::PLUGIN_ABI_MISMATCH,
            "truncated plugin descriptor",
        ));
    }
    if raw.capabilities & !OXI_KNOWN_CAPABILITIES != 0 {
        return Err(OxitoneError::new(
            codes::PLUGIN_MANIFEST_MISMATCH,
            "unknown capability bits",
        ));
    }
    let kind = match raw.kind {
        0 => PluginKind::Instrument,
        1 => PluginKind::Effect,
        _ => {
            return Err(OxitoneError::new(
                codes::PLUGIN_MANIFEST_MISMATCH,
                "invalid plugin kind",
            ))
        }
    };
    let input_layout = layout(raw.input_layout)?;
    let output_layout = layout(raw.output_layout)?;
    if kind == PluginKind::Effect && raw.max_polyphony != 0 {
        return Err(OxitoneError::new(
            codes::PLUGIN_MANIFEST_MISMATCH,
            "effects must not declare max_polyphony",
        ));
    }
    if raw.param_count as usize > OXI_MAX_PARAMS
        || (raw.param_count != 0 && (raw.params.is_null() || !raw.params.is_aligned()))
    {
        return Err(OxitoneError::new(
            codes::PLUGIN_MANIFEST_MISMATCH,
            "invalid parameter table",
        ));
    }
    if raw.resource_count as usize > OXI_MAX_STATIC_RESOURCES
        || (raw.resource_count != 0 && (raw.resources.is_null() || !raw.resources.is_aligned()))
    {
        return Err(OxitoneError::new(
            codes::PLUGIN_MANIFEST_MISMATCH,
            "invalid resource slot table",
        ));
    }
    let mut parameters = Vec::with_capacity(raw.param_count as usize);
    for i in 0..raw.param_count as usize {
        let p = unsafe { *raw.params.add(i) };
        if p.automation > 1 {
            return Err(OxitoneError::new(
                codes::PLUGIN_MANIFEST_MISMATCH,
                "automation must be 0 or 1",
            ));
        }
        parameters.push(ParameterSpec {
            id: unsafe { cstr(p.id, "parameter id")? },
            label: unsafe { cstr(p.label, "parameter label")? },
            unit: match p.unit {
                0 => ParameterUnit::Normalized,
                1 => ParameterUnit::Db,
                2 => ParameterUnit::Hz,
                3 => ParameterUnit::Semitones,
                4 => ParameterUnit::Seconds,
                5 => ParameterUnit::Beats,
                6 => ParameterUnit::Enum,
                _ => {
                    return Err(OxitoneError::new(
                        codes::PLUGIN_MANIFEST_MISMATCH,
                        "invalid parameter unit",
                    ))
                }
            },
            min: p.min,
            max: p.max,
            default: p.default_value,
            smoothing: match p.smoothing {
                0 => ParameterSmoothing::None,
                1 => ParameterSmoothing::Linear,
                2 => ParameterSmoothing::OnePole,
                _ => {
                    return Err(OxitoneError::new(
                        codes::PLUGIN_MANIFEST_MISMATCH,
                        "invalid parameter smoothing",
                    ))
                }
            },
            rate: match p.rate {
                0 => ParameterRate::Control,
                1 => ParameterRate::Audio,
                _ => {
                    return Err(OxitoneError::new(
                        codes::PLUGIN_MANIFEST_MISMATCH,
                        "invalid parameter rate",
                    ))
                }
            },
            automation: Some(p.automation != 0),
            mapping: match p.mapping {
                0 => None,
                1 => Some(oxitone_core::wire::ParameterMapping::Linear),
                2 => Some(oxitone_core::wire::ParameterMapping::Log),
                3 => Some(oxitone_core::wire::ParameterMapping::Bipolar),
                4 => Some(oxitone_core::wire::ParameterMapping::Enum),
                _ => {
                    return Err(OxitoneError::new(
                        codes::PLUGIN_MANIFEST_MISMATCH,
                        "invalid parameter mapping",
                    ))
                }
            },
        });
    }
    let mut resources = Vec::with_capacity(raw.resource_count as usize);
    for i in 0..raw.resource_count as usize {
        let r = unsafe { *raw.resources.add(i) };
        if r.required > 1 {
            return Err(OxitoneError::new(
                codes::PLUGIN_MANIFEST_MISMATCH,
                "resource required must be 0 or 1",
            ));
        }
        let kind = match r.kind {
            OXI_RESOURCE_SAMPLE_PCM => ResourceKind::SamplePcm,
            OXI_RESOURCE_OPAQUE_BYTES => ResourceKind::OpaqueBytes,
            _ => {
                return Err(OxitoneError::new(
                    codes::PLUGIN_MANIFEST_MISMATCH,
                    "invalid resource kind",
                ))
            }
        };
        resources.push(ResourceSlotDescriptor {
            id: unsafe { cstr(r.id, "resource slot id")? },
            kind,
            required: r.required != 0,
        });
    }
    let state_schema = if raw.state_schema.is_null() {
        None
    } else {
        Some(StateSchemaId::owned(unsafe {
            cstr(raw.state_schema, "state schema")?
        }))
    };
    let capabilities = PluginCapabilities {
        sidechain_input: raw.capabilities & OXI_SIDECHAIN != 0,
        reports_tail: raw.capabilities & OXI_REPORTS_TAIL != 0,
        supports_state: raw.capabilities & OXI_SUPPORTS_STATE != 0,
        supports_resources: raw.capabilities & OXI_SUPPORTS_RESOURCES != 0,
        config_migrate: raw.capabilities & OXI_CONFIG_MIGRATE != 0,
        dynamic_resources: raw.capabilities & OXI_DYNAMIC_RESOURCES != 0,
        audio_passthrough: raw.capabilities & OXI_AUDIO_PASSTHROUGH != 0,
        audio_tap: raw.capabilities & OXI_AUDIO_TAP != 0,
        ui_only_params: raw.capabilities & OXI_UI_ONLY_PARAMS != 0,
        transport_aware: raw.capabilities & OXI_TRANSPORT_AWARE != 0,
        midi_input: raw.capabilities & OXI_MIDI_IN != 0,
        midi_output: raw.capabilities & OXI_MIDI_OUT != 0,
        prefer_isolation: raw.capabilities & OXI_PREFER_ISOLATION != 0,
        initial_params_in_create: raw.capabilities & OXI_INITIAL_PARAMS_IN_CREATE != 0,
    };
    if (!resources.is_empty() || capabilities.dynamic_resources) && !capabilities.supports_resources
    {
        return Err(OxitoneError::new(
            codes::PLUGIN_MANIFEST_MISMATCH,
            "resource slots or dynamic resources require OXI_SUPPORTS_RESOURCES capability",
        ));
    }
    if state_schema.is_some() && !capabilities.supports_state {
        return Err(OxitoneError::new(
            codes::PLUGIN_MANIFEST_MISMATCH,
            "state_schema requires OXI_SUPPORTS_STATE capability",
        ));
    }
    let descriptor = PluginDescriptor {
        plugin_id: unsafe { cstr(raw.plugin_id, "plugin id")? },
        plugin_version: unsafe { cstr(raw.plugin_version, "plugin version")? },
        kind,
        input_layout,
        output_layout,
        parameters,
        capabilities,
        resources,
        state_schema,
        max_polyphony: (kind == PluginKind::Instrument && raw.max_polyphony != 0)
            .then_some(raw.max_polyphony),
    };
    descriptor.validate()?;
    Ok(descriptor)
}
