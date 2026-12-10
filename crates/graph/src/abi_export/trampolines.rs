//! Panic-guarded realtime & lifecycle C ABI 1.0 trampolines for [`super::ExportedState`].

use std::ffi::c_void;
use std::mem::size_of;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::addr_of;
use std::slice;

use oxitone_plugin::abi::*;
use oxitone_plugin::TransportInfo;

use super::ExportedState;
use crate::abi::{ParameterEvent, PluginInstance, ProcessContext};

pub(super) struct ExportedInstance {
    state: &'static ExportedState,
    inner: Box<dyn PluginInstance>,
    param_scratch: Vec<ParameterEvent<'static>>,
}

impl ExportedInstance {
    pub(super) fn new(state: &'static ExportedState, inner: Box<dyn PluginInstance>) -> Self {
        Self {
            state,
            inner,
            param_scratch: Vec::with_capacity(OXI_MAX_PARAMS),
        }
    }
}

fn ranges_overlap(a: (usize, usize), b: (usize, usize)) -> bool {
    a.1 > 0 && b.1 > 0 && a.0 < b.0.saturating_add(b.1) && b.0 < a.0.saturating_add(a.1)
}

unsafe fn valid_note_slice<'a>(
    ptr: *const NoteEvent,
    count: u32,
    frames: u32,
) -> Option<&'a [NoteEvent]> {
    if count == 0 {
        return Some(&[]);
    }
    let n = count as usize;
    if ptr.is_null()
        || !ptr.is_aligned()
        || n.checked_mul(size_of::<NoteEvent>())? > isize::MAX as usize
    {
        return None;
    }
    // Validate `kind` discriminant as raw u32 BEFORE creating `&[NoteEvent]`.
    for i in 0..n {
        let p = unsafe { ptr.add(i) };
        let frame_offset = unsafe { addr_of!((*p).frame_offset).read() };
        let kind_raw = unsafe { addr_of!((*p).kind).cast::<u32>().read() };
        let pitch = unsafe { addr_of!((*p).pitch).read() };
        let velocity = unsafe { addr_of!((*p).velocity).read() };
        if frame_offset >= frames
            || (kind_raw != OXI_NOTE_ON && kind_raw != OXI_NOTE_OFF)
            || pitch > 127
            || !velocity.is_finite()
            || !(0.0..=1.0).contains(&velocity)
        {
            return None;
        }
    }
    Some(unsafe { slice::from_raw_parts(ptr, n) })
}

pub(super) unsafe extern "C" fn dispose(ptr: *mut c_void) {
    let typed = ptr.cast::<ExportedInstance>();
    if !typed.is_null() && typed.is_aligned() {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(typed) })));
    }
}

pub(super) unsafe extern "C" fn prepare(ptr: *mut c_void, rate: f64, block: u32) -> u32 {
    let typed = ptr.cast::<ExportedInstance>();
    if typed.is_null() || !typed.is_aligned() {
        return 1;
    }
    match catch_unwind(AssertUnwindSafe(|| {
        unsafe { &mut *typed }.inner.try_prepare(rate, block)
    })) {
        Ok(Ok(())) => 0,
        _ => 1,
    }
}

pub(super) unsafe extern "C" fn process(
    ptr: *mut c_void,
    ctx_ptr: *const OxiProcessContextV1,
) -> u32 {
    let typed = ptr.cast::<ExportedInstance>();
    if typed.is_null() || !typed.is_aligned() || ctx_ptr.is_null() || !ctx_ptr.is_aligned() {
        return 1;
    }
    let struct_size = unsafe { addr_of!((*ctx_ptr).struct_size).read() };
    if (struct_size as usize) < size_of::<OxiProcessContextV1>() {
        return 1;
    }
    catch_unwind(AssertUnwindSafe(|| -> u32 {
        let inst = unsafe { &mut *typed };
        let raw = unsafe { &*ctx_ptr };
        let frames = raw.frames as usize;
        let byte_len = match frames.checked_mul(size_of::<f32>()) {
            Some(n) if n <= isize::MAX as usize => n,
            _ => return 1,
        };
        if !raw.sample_rate.is_finite() || !(1.0..=768_000.0).contains(&raw.sample_rate) {
            return 1;
        }
        let in_count = raw.input_count as usize;
        let out_count = raw.output_count as usize;
        let sc_count = raw.sidechain_count as usize;
        if in_count != inst.state.input_count
            || out_count != inst.state.output_count
            || (sc_count != 0 && sc_count != 2)
        {
            return 1;
        }
        if (in_count > 0 && (raw.inputs.is_null() || !raw.inputs.is_aligned()))
            || (out_count > 0 && (raw.outputs.is_null() || !raw.outputs.is_aligned()))
            || (sc_count > 0 && (raw.sidechain.is_null() || !raw.sidechain.is_aligned()))
        {
            return 1;
        }
        let mut out_ranges = [(0usize, 0usize); 2];
        let mut out_ptrs = [std::ptr::null_mut::<f32>(); 2];
        for i in 0..out_count {
            let p = unsafe { *raw.outputs.add(i) };
            if p.is_null() || !p.is_aligned() {
                return 1;
            }
            out_ptrs[i] = p;
            out_ranges[i] = (p as usize, byte_len);
        }
        if out_count == 2 && ranges_overlap(out_ranges[0], out_ranges[1]) {
            return 1;
        }
        let mut in_slices: [&[f32]; 2] = [&[], &[]];
        for i in 0..in_count {
            let p = unsafe { *raw.inputs.add(i) };
            if p.is_null() || !p.is_aligned() {
                return 1;
            }
            let r = (p as usize, byte_len);
            if out_ranges[..out_count]
                .iter()
                .any(|&o| ranges_overlap(o, r))
            {
                return 1;
            }
            in_slices[i] = unsafe { slice::from_raw_parts(p, frames) };
        }
        let mut sc_slices: [&[f32]; 2] = [&[], &[]];
        for i in 0..sc_count {
            let p = unsafe { *raw.sidechain.add(i) };
            if p.is_null() || !p.is_aligned() {
                return 1;
            }
            let r = (p as usize, byte_len);
            if out_ranges[..out_count]
                .iter()
                .any(|&o| ranges_overlap(o, r))
            {
                return 1;
            }
            sc_slices[i] = unsafe { slice::from_raw_parts(p, frames) };
        }
        let mut out_slices: [&mut [f32]; 2] = [&mut [], &mut []];
        for i in 0..out_count {
            out_slices[i] = unsafe { slice::from_raw_parts_mut(out_ptrs[i], frames) };
        }
        let Some(notes) = (unsafe { valid_note_slice(raw.notes, raw.note_count, raw.frames) })
        else {
            return 1;
        };
        inst.param_scratch.clear();
        if raw.parameter_count > 0 {
            let n = raw.parameter_count as usize;
            if n > inst.param_scratch.capacity()
                || raw.parameters.is_null()
                || !raw.parameters.is_aligned()
            {
                return 1;
            }
            let events = unsafe { slice::from_raw_parts(raw.parameters, n) };
            for ev in events {
                if ev.frame_offset >= raw.frames || !ev.value.is_finite() {
                    return 1;
                }
                let Some(id) = inst.state.param_ids.get(ev.parameter_index as usize) else {
                    return 1;
                };
                inst.param_scratch.push(ParameterEvent {
                    frame_offset: ev.frame_offset,
                    parameter_id: id.as_str(),
                    value: ev.value,
                });
            }
        }
        let transport = if raw.transport.is_null() {
            None
        } else {
            if !raw.transport.is_aligned() {
                return 1;
            }
            let t_size = unsafe { addr_of!((*raw.transport).struct_size).read() };
            if (t_size as usize) < size_of::<OxiTransportInfoV1>() {
                return 1;
            }
            TransportInfo::from_raw(unsafe { &*raw.transport })
        };
        let mut pctx = ProcessContext {
            frames,
            sample_rate: raw.sample_rate,
            inputs: &in_slices[..in_count],
            outputs: &mut out_slices[..out_count],
            note_events: notes,
            parameter_events: &inst.param_scratch,
            sidechain: (sc_count == 2).then_some(&sc_slices[..]),
            transport,
        };
        inst.inner.process(&mut pctx);
        0
    }))
    .unwrap_or(1)
}

pub(super) unsafe extern "C" fn reset(ptr: *mut c_void, reason: u32) {
    let typed = ptr.cast::<ExportedInstance>();
    if typed.is_null() || !typed.is_aligned() {
        return;
    }
    let reason = match reason {
        OXI_RESET_SEEK => ResetReason::Seek,
        OXI_RESET_LOOP => ResetReason::Loop,
        _ => ResetReason::Flush,
    };
    let _ = catch_unwind(AssertUnwindSafe(|| {
        unsafe { &mut *typed }.inner.reset_with_reason(reason);
    }));
}

pub(super) unsafe extern "C" fn tail_frames(ptr: *const c_void) -> u64 {
    let typed = ptr.cast::<ExportedInstance>();
    if typed.is_null() || !typed.is_aligned() {
        return 0;
    }
    catch_unwind(AssertUnwindSafe(|| unsafe { &*typed }.inner.tail_frames())).unwrap_or(0)
}

pub(super) unsafe extern "C" fn latency_frames(ptr: *const c_void) -> u64 {
    let typed = ptr.cast::<ExportedInstance>();
    if typed.is_null() || !typed.is_aligned() {
        return 0;
    }
    catch_unwind(AssertUnwindSafe(|| {
        unsafe { &*typed }.inner.latency_frames()
    }))
    .unwrap_or(0)
}

pub(super) unsafe extern "C" fn sync_lookahead_frames(ptr: *const c_void) -> u64 {
    let typed = ptr.cast::<ExportedInstance>();
    if typed.is_null() || !typed.is_aligned() {
        return 0;
    }
    catch_unwind(AssertUnwindSafe(|| {
        unsafe { &*typed }.inner.sync_lookahead_frames()
    }))
    .unwrap_or(0)
}
