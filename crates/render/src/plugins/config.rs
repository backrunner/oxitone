//! Control-thread ABI 1.0 configuration validation and parameter mapping.

use std::collections::BTreeMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::mem::size_of;
use std::panic::{catch_unwind, AssertUnwindSafe};

use oxitone_core::OxitoneError;
use oxitone_graph::abi_c::{
    OxiInitialParamV1, OxiResourceBindingV1, OxiStateViewV1, OxiValidateContextV1,
};
use oxitone_graph::{ConfigValidationContext, PluginDescriptor};

use super::LoadedPlugin;

pub(super) fn map_initial_params(
    descriptor: &PluginDescriptor,
    parameters: &BTreeMap<String, f64>,
) -> Vec<OxiInitialParamV1> {
    let mut out = Vec::with_capacity(parameters.len());
    for (id, &value) in parameters {
        if let Some(index) = descriptor.parameters.iter().position(|p| &p.id == id) {
            out.push(OxiInitialParamV1 {
                parameter_index: index as u32,
                value,
            });
        }
    }
    out
}

struct ValidateBridge<'a> {
    sample_frames: &'a dyn Fn(&str) -> Option<u64>,
}

unsafe extern "C" fn validate_sample_frames_trampoline(
    user_data: *const c_void,
    sample_id: *const c_char,
    out_frames: *mut u64,
) -> u32 {
    if user_data.is_null()
        || sample_id.is_null()
        || out_frames.is_null()
        || !out_frames.is_aligned()
        || !(user_data as *const ValidateBridge<'_>).is_aligned()
    {
        return 1;
    }
    match catch_unwind(AssertUnwindSafe(|| {
        let bridge = unsafe { &*(user_data as *const ValidateBridge<'_>) };
        let id = unsafe { CStr::from_ptr(sample_id) }.to_str().ok()?;
        (bridge.sample_frames)(id)
    })) {
        Ok(Some(frames)) => {
            unsafe { *out_frames = frames };
            0
        }
        _ => 1,
    }
}

pub(super) fn run_validate_config(
    shared: &LoadedPlugin,
    ctx: &ConfigValidationContext<'_>,
) -> Result<(), OxitoneError> {
    let Some(validate_fn) = shared.entry.validate_config else {
        return Ok(());
    };
    let state_bytes: Vec<u8> = match ctx.state {
        Some(value) => serde_json::to_vec(value)
            .map_err(|e| OxitoneError::new("PluginConfigInvalid", e.to_string()))?,
        None => Vec::new(),
    };
    let schema_cstr = shared
        .descriptor
        .state_schema
        .as_ref()
        .map(|s| CString::new(s.as_str()))
        .transpose()
        .map_err(|_| OxitoneError::new("PluginConfigInvalid", "state schema contains NUL"))?;
    let initial = map_initial_params(&shared.descriptor, ctx.parameters);
    let mut binding_strings: Vec<(CString, CString)> = Vec::new();
    if let Some(resources) = ctx.resources {
        binding_strings.reserve(resources.len());
        for (slot, sample_id) in resources {
            let slot_c = CString::new(slot.as_str())
                .map_err(|_| OxitoneError::new("PluginConfigInvalid", "slot id contains NUL"))?;
            let sample_c = CString::new(sample_id.as_str())
                .map_err(|_| OxitoneError::new("PluginConfigInvalid", "sample id contains NUL"))?;
            binding_strings.push((slot_c, sample_c));
        }
    }
    let raw_bindings: Vec<OxiResourceBindingV1> = binding_strings
        .iter()
        .map(|(slot_c, sample_c)| OxiResourceBindingV1 {
            slot_id: slot_c.as_ptr(),
            sample_id: sample_c.as_ptr(),
        })
        .collect();
    let bridge = ValidateBridge {
        sample_frames: ctx.sample_frames,
    };
    let raw_ctx = OxiValidateContextV1 {
        struct_size: size_of::<OxiValidateContextV1>() as u32,
        state: OxiStateViewV1 {
            bytes: if state_bytes.is_empty() {
                std::ptr::null()
            } else {
                state_bytes.as_ptr()
            },
            len: state_bytes.len() as u64,
            schema: schema_cstr
                .as_ref()
                .map_or(std::ptr::null(), |s| s.as_ptr()),
        },
        has_state: u8::from(ctx.state.is_some()),
        initial_parameters: if initial.is_empty() {
            std::ptr::null()
        } else {
            initial.as_ptr()
        },
        initial_parameter_count: initial.len() as u32,
        resource_bindings: if raw_bindings.is_empty() {
            std::ptr::null()
        } else {
            raw_bindings.as_ptr()
        },
        resource_binding_count: raw_bindings.len() as u32,
        user_data: &bridge as *const ValidateBridge<'_> as *const c_void,
        sample_frames: Some(validate_sample_frames_trampoline),
    };
    let mut err_buf = [0 as c_char; 512];
    let status = unsafe { validate_fn(&raw_ctx, err_buf.as_mut_ptr(), err_buf.len() as u32) };
    if status != 0 {
        err_buf[511] = 0;
        let msg = unsafe { CStr::from_ptr(err_buf.as_ptr()) }
            .to_str()
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or("plugin rejected configuration state");
        return Err(OxitoneError::with_path(
            "PluginConfigInvalid",
            msg,
            ctx.path,
        ));
    }
    Ok(())
}
