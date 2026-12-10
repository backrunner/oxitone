//! Control-thread C ABI 1.0 host callback trampolines (`resolve_sample`, tempo queries).

use std::ffi::{c_char, c_void, CStr};
use std::mem::size_of;
use std::panic::{catch_unwind, AssertUnwindSafe};

use oxitone_core::Beat;
use oxitone_graph::abi_c::{OxiHostCallbacksV1, OxiResourceViewV1};
use oxitone_graph::HostCallbacks;

use super::create::ResourceLease;

pub(super) struct CreateCallbackBridge<'a> {
    pub callbacks: &'a dyn HostCallbacks,
    pub lease: &'a mut ResourceLease,
}

impl<'a> CreateCallbackBridge<'a> {
    pub(super) fn raw_callbacks(&mut self) -> OxiHostCallbacksV1 {
        OxiHostCallbacksV1 {
            struct_size: size_of::<OxiHostCallbacksV1>() as u32,
            user_data: (self as *mut Self) as *const c_void,
            resolve_sample: Some(resolve_sample_trampoline),
            beat_to_frame: Some(beat_to_frame_trampoline),
            bpm_at_frame: Some(bpm_at_frame_trampoline),
            tempo_range: Some(tempo_range_trampoline),
        }
    }
}

unsafe extern "C" fn resolve_sample_trampoline(
    user_data: *const c_void,
    sample_id: *const c_char,
    out: *mut OxiResourceViewV1,
) -> u32 {
    if user_data.is_null()
        || sample_id.is_null()
        || out.is_null()
        || !out.is_aligned()
        || !(user_data as *mut CreateCallbackBridge<'_>).is_aligned()
    {
        return 1;
    }
    match catch_unwind(AssertUnwindSafe(|| {
        let bridge = unsafe { &mut *(user_data as *mut CreateCallbackBridge<'_>) };
        let id = unsafe { CStr::from_ptr(sample_id) }.to_str().ok()?;
        let sample = bridge.callbacks.resolve_sample(id)?;
        bridge.lease.lease_dynamic(id, sample)
    })) {
        Ok(Some(view)) => {
            unsafe { *out = view };
            0
        }
        _ => 1,
    }
}

unsafe extern "C" fn beat_to_frame_trampoline(
    user_data: *const c_void,
    beat: f64,
    out_frame: *mut u64,
) -> u32 {
    if user_data.is_null()
        || out_frame.is_null()
        || !out_frame.is_aligned()
        || !(user_data as *const CreateCallbackBridge<'_>).is_aligned()
        || !beat.is_finite()
    {
        return 1;
    }
    match catch_unwind(AssertUnwindSafe(|| {
        let bridge = unsafe { &*(user_data as *const CreateCallbackBridge<'_>) };
        let beat = Beat::from_f64(beat).ok()?;
        bridge.callbacks.beat_to_frame(beat)
    })) {
        Ok(Some(frame)) => {
            unsafe { *out_frame = frame };
            0
        }
        _ => 1,
    }
}

unsafe extern "C" fn bpm_at_frame_trampoline(user_data: *const c_void, frame: u64) -> f64 {
    if user_data.is_null() || !(user_data as *const CreateCallbackBridge<'_>).is_aligned() {
        return f64::NAN;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let bridge = unsafe { &*(user_data as *const CreateCallbackBridge<'_>) };
        bridge.callbacks.bpm_at_frame(frame).unwrap_or(f64::NAN)
    }))
    .unwrap_or(f64::NAN)
}

unsafe extern "C" fn tempo_range_trampoline(
    user_data: *const c_void,
    out_min: *mut f64,
    out_max: *mut f64,
) -> u32 {
    if user_data.is_null()
        || out_min.is_null()
        || out_max.is_null()
        || !out_min.is_aligned()
        || !out_max.is_aligned()
        || !(user_data as *const CreateCallbackBridge<'_>).is_aligned()
    {
        return 1;
    }
    match catch_unwind(AssertUnwindSafe(|| {
        let bridge = unsafe { &*(user_data as *const CreateCallbackBridge<'_>) };
        bridge.callbacks.tempo_range()
    })) {
        Ok(Some((lo, hi))) => {
            unsafe {
                *out_min = lo;
                *out_max = hi;
            }
            0
        }
        _ => 1,
    }
}
