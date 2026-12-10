//! Control-thread raw C ABI 1.0 context parsing helpers.

use std::ffi::CStr;
use std::mem::size_of;
use std::slice;

use crate::abi::{
    OxiHostCallbacksV1, OxiHostContextV1, OxiResourceViewV1, OxiValidateContextV1, ResampleTier,
    ResourceKind, OXI_MAX_DYNAMIC_RESOURCES, OXI_MAX_PARAMS, OXI_RESAMPLE_SINC512,
    OXI_RESAMPLE_SINC64, OXI_RESOURCE_OPAQUE_BYTES, OXI_RESOURCE_SAMPLE_PCM,
};
use crate::context::{HostContext, ResourceView, ValidateContext};

pub(crate) unsafe fn parse_resource_view<'a>(r: &OxiResourceViewV1) -> Option<ResourceView<'a>> {
    if r.slot_id.is_null() {
        return None;
    }
    let slot_id = unsafe { CStr::from_ptr(r.slot_id) }.to_str().ok()?;
    let kind = match r.kind {
        OXI_RESOURCE_SAMPLE_PCM => ResourceKind::SamplePcm,
        OXI_RESOURCE_OPAQUE_BYTES => ResourceKind::OpaqueBytes,
        _ => return None,
    };
    let mut pcm = Vec::new();
    if kind == ResourceKind::SamplePcm {
        if r.channels > 2
            || (r.channels > 0 && (r.pcm_channels.is_null() || !r.pcm_channels.is_aligned()))
        {
            return None;
        }
        let frames = usize::try_from(r.frames).ok()?;
        if frames.checked_mul(size_of::<f32>())? > isize::MAX as usize {
            return None;
        }
        for c in 0..r.channels as usize {
            let ch_ptr = unsafe { *r.pcm_channels.add(c) };
            if frames > 0 && (ch_ptr.is_null() || !ch_ptr.is_aligned()) {
                return None;
            }
            let s = if frames == 0 {
                &[][..]
            } else {
                unsafe { slice::from_raw_parts(ch_ptr, frames) }
            };
            pcm.push(s);
        }
    }
    let byte_len = usize::try_from(r.byte_len).ok()?;
    if byte_len > isize::MAX as usize {
        return None;
    }
    let bytes = if byte_len == 0 {
        &[][..]
    } else if r.bytes.is_null() {
        return None;
    } else {
        unsafe { slice::from_raw_parts(r.bytes, byte_len) }
    };
    let source_sample_rate = if r.source_sample_rate.is_finite() && r.source_sample_rate >= 1.0 {
        r.source_sample_rate
    } else {
        r.sample_rate
    };
    let musical_length_beats = (r.musical_length_beats.is_finite() && r.musical_length_beats > 0.0)
        .then_some(r.musical_length_beats);
    let loop_points =
        (kind == ResourceKind::SamplePcm && r.loop_end > r.loop_start && r.loop_end <= r.frames)
            .then_some((r.loop_start, r.loop_end));
    Some(ResourceView {
        slot_id,
        kind,
        sample_rate: r.sample_rate,
        source_sample_rate,
        musical_length_beats,
        loop_points,
        pcm,
        bytes,
    })
}

pub(crate) unsafe fn parse_host_context<'a>(
    raw_ptr: *const OxiHostContextV1,
) -> Option<HostContext<'a>> {
    if raw_ptr.is_null() || !raw_ptr.is_aligned() {
        return None;
    }
    let struct_size = unsafe { std::ptr::addr_of!((*raw_ptr).struct_size).read() };
    if (struct_size as usize) < size_of::<OxiHostContextV1>() {
        return None;
    }
    let raw = unsafe { &*raw_ptr };
    if !raw.sample_rate.is_finite()
        || !(1.0..=768_000.0).contains(&raw.sample_rate)
        || raw.max_block_size == 0
        || raw.max_block_size > 65_536
    {
        return None;
    }
    let resample_quality = match raw.resample_quality {
        OXI_RESAMPLE_SINC64 => ResampleTier::Sinc64,
        OXI_RESAMPLE_SINC512 => ResampleTier::Sinc512,
        _ => ResampleTier::Sinc256,
    };
    let state_bytes = if raw.state.len == 0 {
        &[]
    } else if raw.state.bytes.is_null() || raw.state.len > 16 * 1024 * 1024 {
        return None;
    } else {
        unsafe { slice::from_raw_parts(raw.state.bytes, raw.state.len as usize) }
    };
    let state_schema = if raw.state.schema.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(raw.state.schema) }.to_str().ok()?)
    };
    if raw.resource_count as usize > OXI_MAX_DYNAMIC_RESOURCES
        || (raw.resource_count > 0 && (raw.resources.is_null() || !raw.resources.is_aligned()))
    {
        return None;
    }
    let mut resources = Vec::with_capacity(raw.resource_count as usize);
    for i in 0..raw.resource_count as usize {
        let r = unsafe { &*raw.resources.add(i) };
        resources.push(unsafe { parse_resource_view(r)? });
    }
    if raw.initial_parameter_count as usize > OXI_MAX_PARAMS
        || (raw.initial_parameter_count > 0
            && (raw.initial_parameters.is_null() || !raw.initial_parameters.is_aligned()))
    {
        return None;
    }
    let initial_parameters = if raw.initial_parameter_count == 0 {
        &[]
    } else {
        unsafe {
            slice::from_raw_parts(raw.initial_parameters, raw.initial_parameter_count as usize)
        }
    };
    let callbacks = if raw.callbacks.is_null() {
        None
    } else if !raw.callbacks.is_aligned() {
        return None;
    } else {
        let cb_size = unsafe { std::ptr::addr_of!((*raw.callbacks).struct_size).read() };
        if (cb_size as usize) < size_of::<OxiHostCallbacksV1>() {
            return None;
        }
        Some(unsafe { &*raw.callbacks })
    };
    Some(HostContext::new(
        raw.sample_rate,
        raw.max_block_size,
        resample_quality,
        state_bytes,
        state_schema,
        resources,
        initial_parameters,
        callbacks,
    ))
}

pub(crate) unsafe fn parse_validate_context<'a>(
    raw_ptr: *const OxiValidateContextV1,
) -> Option<ValidateContext<'a>> {
    if raw_ptr.is_null() || !raw_ptr.is_aligned() {
        return None;
    }
    let struct_size = unsafe { std::ptr::addr_of!((*raw_ptr).struct_size).read() };
    if (struct_size as usize) < size_of::<OxiValidateContextV1>() {
        return None;
    }
    let raw = unsafe { &*raw_ptr };
    let state_bytes = if raw.state.len == 0 {
        &[]
    } else if raw.state.bytes.is_null() || raw.state.len > 16 * 1024 * 1024 {
        return None;
    } else {
        unsafe { slice::from_raw_parts(raw.state.bytes, raw.state.len as usize) }
    };
    let state_schema = if raw.state.schema.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(raw.state.schema) }.to_str().ok()?)
    };
    if raw.initial_parameter_count as usize > OXI_MAX_PARAMS
        || (raw.initial_parameter_count > 0
            && (raw.initial_parameters.is_null() || !raw.initial_parameters.is_aligned()))
    {
        return None;
    }
    let initial_parameters = if raw.initial_parameter_count == 0 {
        &[]
    } else {
        unsafe {
            slice::from_raw_parts(raw.initial_parameters, raw.initial_parameter_count as usize)
        }
    };
    if raw.resource_binding_count as usize > OXI_MAX_DYNAMIC_RESOURCES
        || (raw.resource_binding_count > 0
            && (raw.resource_bindings.is_null() || !raw.resource_bindings.is_aligned()))
    {
        return None;
    }
    let mut resource_bindings = Vec::with_capacity(raw.resource_binding_count as usize);
    for i in 0..raw.resource_binding_count as usize {
        let b = unsafe { &*raw.resource_bindings.add(i) };
        if b.slot_id.is_null() || b.sample_id.is_null() {
            return None;
        }
        let slot = unsafe { CStr::from_ptr(b.slot_id) }.to_str().ok()?;
        let sample = unsafe { CStr::from_ptr(b.sample_id) }.to_str().ok()?;
        resource_bindings.push((slot, sample));
    }
    Some(ValidateContext::new(
        raw.has_state != 0,
        state_bytes,
        state_schema,
        initial_parameters,
        resource_bindings,
        raw.user_data,
        raw.sample_frames,
    ))
}
