//! Control-thread C ABI 1.0 `validate_config` trampoline.

use std::collections::BTreeMap;
use std::ffi::{c_char, CStr, CString};
use std::mem::size_of;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::{self, addr_of};
use std::slice;

use oxitone_plugin::abi::*;

use super::control::checked_bytes;
use super::EXPORTED_SINGLETON;
use crate::abi::ConfigValidationContext;

pub(super) unsafe extern "C" fn validate_config(
    ctx_ptr: *const OxiValidateContextV1,
    err_buf: *mut c_char,
    err_cap: u32,
) -> u32 {
    let Some(&state) = EXPORTED_SINGLETON.get() else {
        return 1;
    };
    if ctx_ptr.is_null() || !ctx_ptr.is_aligned() {
        return 1;
    }
    let struct_size = unsafe { addr_of!((*ctx_ptr).struct_size).read() };
    if (struct_size as usize) < size_of::<OxiValidateContextV1>() {
        return 1;
    }
    let raw = unsafe { &*ctx_ptr };
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<(), String> {
        let state_val = if raw.has_state == 0 {
            None
        } else {
            let bytes = unsafe { checked_bytes(raw.state.bytes, raw.state.len) }
                .ok_or_else(|| "invalid state buffer".to_string())?;
            Some(serde_json::from_slice(bytes).map_err(|e| e.to_string())?)
        };
        let mut parameters = BTreeMap::new();
        if raw.initial_parameter_count > 0 {
            let n = raw.initial_parameter_count as usize;
            if n > OXI_MAX_PARAMS
                || raw.initial_parameters.is_null()
                || !raw.initial_parameters.is_aligned()
            {
                return Err("invalid initial parameters buffer".into());
            }
            let s = unsafe { slice::from_raw_parts(raw.initial_parameters, n) };
            for p in s {
                if let Some(id) = state.param_ids.get(p.parameter_index as usize) {
                    parameters.insert(id.clone(), p.value);
                }
            }
        }
        let mut bindings = BTreeMap::new();
        if raw.resource_binding_count > 0 {
            let n = raw.resource_binding_count as usize;
            if n > OXI_MAX_DYNAMIC_RESOURCES
                || raw.resource_bindings.is_null()
                || !raw.resource_bindings.is_aligned()
            {
                return Err("invalid resource bindings buffer".into());
            }
            let s = unsafe { slice::from_raw_parts(raw.resource_bindings, n) };
            for b in s {
                if b.slot_id.is_null() || b.sample_id.is_null() {
                    return Err("null resource binding string".into());
                }
                let slot = unsafe { CStr::from_ptr(b.slot_id) }
                    .to_str()
                    .map_err(|_| "invalid slot utf8")?;
                let smp = unsafe { CStr::from_ptr(b.sample_id) }
                    .to_str()
                    .map_err(|_| "invalid sample utf8")?;
                bindings.insert(slot.to_owned(), smp.to_owned());
            }
        }
        let sample_frames = |id: &str| -> Option<u64> {
            let f = raw.sample_frames?;
            let c_id = CString::new(id).ok()?;
            let mut frames = 0u64;
            (unsafe { f(raw.user_data, c_id.as_ptr(), &mut frames) } == 0).then_some(frames)
        };
        let vctx = ConfigValidationContext {
            path: "$.state",
            parameters: &parameters,
            state: state_val.as_ref(),
            resources: (!bindings.is_empty()).then_some(&bindings),
            sample_frames: &sample_frames,
        };
        state.factory.validate_config(&vctx).map_err(|e| e.message)
    }));
    match res {
        Ok(Ok(())) => 0,
        Ok(Err(msg)) => {
            if !err_buf.is_null() && err_cap > 0 {
                let mut n = msg.len().min((err_cap as usize) - 1);
                while n > 0 && !msg.is_char_boundary(n) {
                    n -= 1;
                }
                unsafe {
                    ptr::copy_nonoverlapping(msg.as_ptr(), err_buf.cast::<u8>(), n);
                    *err_buf.add(n) = 0;
                }
            }
            1
        }
        Err(_) => 1,
    }
}
