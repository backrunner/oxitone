//! Control-thread C ABI 1.0 `create` trampoline and host callback bridge.

use std::collections::BTreeMap;
use std::ffi::{c_void, CStr, CString};
use std::mem::size_of;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::{self, addr_of};
use std::slice;
use std::sync::Arc;

use oxitone_core::wire::ResampleQuality;
use oxitone_core::Beat;
use oxitone_plugin::abi::*;
use oxitone_samples::{LoopPoints, PreparedSample};

use super::trampolines::ExportedInstance;
use super::EXPORTED_SINGLETON;
use crate::abi::{CreateContext, HostCallbacks, HostContext, PluginResources, PreparedResource};

struct CCallbacksAdapter<'a> {
    raw: &'a OxiHostCallbacksV1,
}

impl HostCallbacks for CCallbacksAdapter<'_> {
    fn resolve_sample(&self, sample_id: &str) -> Option<Arc<PreparedSample>> {
        let resolve = self.raw.resolve_sample?;
        let c_id = CString::new(sample_id).ok()?;
        let mut view = OxiResourceViewV1 {
            slot_id: ptr::null(),
            kind: 0,
            channels: 0,
            frames: 0,
            sample_rate: 0.0,
            source_sample_rate: 0.0,
            musical_length_beats: f64::NAN,
            loop_start: 0,
            loop_end: 0,
            pcm_channels: ptr::null(),
            bytes: ptr::null(),
            byte_len: 0,
        };
        if unsafe { resolve(self.raw.user_data, c_id.as_ptr(), &mut view) } != 0 {
            return None;
        }
        unsafe { sample_from_view(&view) }
    }

    fn beat_to_frame(&self, beat: Beat) -> Option<u64> {
        let f = self.raw.beat_to_frame?;
        let mut frame = 0u64;
        (unsafe { f(self.raw.user_data, beat.to_f64(), &mut frame) } == 0).then_some(frame)
    }

    fn bpm_at_frame(&self, frame: u64) -> Option<f64> {
        let f = self.raw.bpm_at_frame?;
        let bpm = unsafe { f(self.raw.user_data, frame) };
        (bpm.is_finite() && bpm > 0.0).then_some(bpm)
    }

    fn tempo_range(&self) -> Option<(f64, f64)> {
        let f = self.raw.tempo_range?;
        let (mut lo, mut hi) = (0.0, 0.0);
        if unsafe { f(self.raw.user_data, &mut lo, &mut hi) } == 0
            && lo.is_finite()
            && hi.is_finite()
            && lo > 0.0
            && hi >= lo
        {
            Some((lo, hi))
        } else {
            None
        }
    }
}

pub(super) unsafe fn checked_bytes<'a>(ptr: *const u8, len: u64) -> Option<&'a [u8]> {
    let n = usize::try_from(len).ok()?;
    if n == 0 {
        return Some(&[]);
    }
    if ptr.is_null() || n > isize::MAX as usize {
        return None;
    }
    Some(unsafe { slice::from_raw_parts(ptr, n) })
}

unsafe fn sample_from_view(r: &OxiResourceViewV1) -> Option<Arc<PreparedSample>> {
    if r.kind != OXI_RESOURCE_SAMPLE_PCM
        || r.channels == 0
        || r.channels > 2
        || !r.sample_rate.is_finite()
        || !(1.0..=768_000.0).contains(&r.sample_rate)
    {
        return None;
    }
    let frames = usize::try_from(r.frames).ok()?;
    if frames.checked_mul(size_of::<f32>())? > isize::MAX as usize {
        return None;
    }
    if r.pcm_channels.is_null() || !r.pcm_channels.is_aligned() {
        return None;
    }
    let mut channels = Vec::with_capacity(r.channels as usize);
    for c in 0..r.channels as usize {
        let ptr = unsafe { *r.pcm_channels.add(c) };
        let data = if frames == 0 {
            Vec::new()
        } else {
            if ptr.is_null() || !ptr.is_aligned() {
                return None;
            }
            unsafe { slice::from_raw_parts(ptr, frames) }.to_vec()
        };
        channels.push(data);
    }
    let sr = r.sample_rate.round().max(1.0) as u32;
    let mut sample = PreparedSample::from_pcm(channels, sr);
    if r.source_sample_rate.is_finite() && (1.0..=768_000.0).contains(&r.source_sample_rate) {
        sample.metadata.source_sample_rate = r.source_sample_rate.round().max(1.0) as u32;
    }
    if r.musical_length_beats.is_finite() && r.musical_length_beats > 0.0 {
        sample.musical_length_beats = Beat::from_f64(r.musical_length_beats).ok();
    }
    if r.loop_end > r.loop_start && r.loop_end <= r.frames {
        sample.loop_points = Some(LoopPoints {
            start_frame: r.loop_start,
            end_frame: r.loop_end,
        });
    }
    Some(Arc::new(sample))
}

pub(super) unsafe extern "C" fn create(host_ptr: *const OxiHostContextV1) -> *mut c_void {
    let Some(&state) = EXPORTED_SINGLETON.get() else {
        return ptr::null_mut();
    };
    if host_ptr.is_null() || !host_ptr.is_aligned() {
        return ptr::null_mut();
    }
    let struct_size = unsafe { addr_of!((*host_ptr).struct_size).read() };
    if (struct_size as usize) < size_of::<OxiHostContextV1>() {
        return ptr::null_mut();
    }
    let raw = unsafe { &*host_ptr };
    if !raw.sample_rate.is_finite()
        || !(1.0..=768_000.0).contains(&raw.sample_rate)
        || raw.max_block_size == 0
        || raw.max_block_size > 65_536
    {
        return ptr::null_mut();
    }
    let result = catch_unwind(AssertUnwindSafe(|| -> Option<ExportedInstance> {
        let state_val = if raw.state.len == 0 {
            None
        } else {
            let bytes = unsafe { checked_bytes(raw.state.bytes, raw.state.len)? };
            Some(serde_json::from_slice(bytes).ok()?)
        };
        let mut parameters = BTreeMap::new();
        if raw.initial_parameter_count > 0 {
            let n = raw.initial_parameter_count as usize;
            if n > OXI_MAX_PARAMS
                || raw.initial_parameters.is_null()
                || !raw.initial_parameters.is_aligned()
            {
                return None;
            }
            let slice = unsafe { slice::from_raw_parts(raw.initial_parameters, n) };
            for p in slice {
                let id = state.param_ids.get(p.parameter_index as usize)?;
                parameters.insert(id.clone(), p.value);
            }
        }
        let mut resources = PluginResources::new();
        if raw.resource_count > 0 {
            let n = raw.resource_count as usize;
            if n > OXI_MAX_DYNAMIC_RESOURCES
                || raw.resources.is_null()
                || !raw.resources.is_aligned()
            {
                return None;
            }
            let views = unsafe { slice::from_raw_parts(raw.resources, n) };
            for view in views {
                if view.slot_id.is_null() {
                    return None;
                }
                let slot = unsafe { CStr::from_ptr(view.slot_id) }
                    .to_str()
                    .ok()?
                    .to_owned();
                let res = match view.kind {
                    OXI_RESOURCE_SAMPLE_PCM => {
                        PreparedResource::SamplePcm(unsafe { sample_from_view(view)? })
                    }
                    OXI_RESOURCE_OPAQUE_BYTES => {
                        let bytes = unsafe { checked_bytes(view.bytes, view.byte_len)? }.to_vec();
                        PreparedResource::OpaqueBytes(Arc::from(bytes))
                    }
                    _ => return None,
                };
                resources.insert(slot, res);
            }
        }
        let host = HostContext {
            sample_rate: raw.sample_rate,
            max_block_size: raw.max_block_size,
        };
        let resample_quality = match raw.resample_quality {
            OXI_RESAMPLE_SINC64 => ResampleQuality::Sinc64,
            OXI_RESAMPLE_SINC512 => ResampleQuality::Sinc512,
            _ => ResampleQuality::Sinc256,
        };
        let cb_adapter = if raw.callbacks.is_null() {
            None
        } else {
            if !raw.callbacks.is_aligned() {
                return None;
            }
            let cb_size = unsafe { addr_of!((*raw.callbacks).struct_size).read() };
            if (cb_size as usize) < size_of::<OxiHostCallbacksV1>() {
                return None;
            }
            Some(CCallbacksAdapter {
                raw: unsafe { &*raw.callbacks },
            })
        };
        let create_ctx = CreateContext {
            host: &host,
            resample_quality,
            parameters: &parameters,
            state: state_val.as_ref(),
            resources: &resources,
            callbacks: cb_adapter.as_ref().map(|c| c as &dyn HostCallbacks),
        };
        let inner = state.factory.try_create_v3(&create_ctx).ok()?;
        // ABI 1 has no channel binding hook. Refuse an unrepresentable
        // patch instead of silently dropping its insert modulation.
        if !inner.insert_links().is_empty() {
            return None;
        }
        Some(ExportedInstance::new(state, inner))
    }));
    match result {
        Ok(Some(inst)) => Box::into_raw(Box::new(inst)).cast(),
        _ => ptr::null_mut(),
    }
}
