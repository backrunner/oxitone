//! Realtime-safe per-block FFI slicing for Plugin ABI 1.0.

use std::mem::size_of;
use std::slice;

use crate::abi::{
    NoteEvent, OxiParameterEventV1, OxiProcessContextV1, OxiTransportInfoV1, OXI_MAX_PARAMS,
};
use crate::context::PluginFault;
use crate::descriptor::PluginMeta;
use crate::transport::TransportInfo;

/// Safe per-block processing view borrowing host-owned non-interleaved buffers.
pub struct ProcessBlock<'a> {
    pub frames: usize,
    pub sample_rate: f64,
    pub inputs: &'a [&'a [f32]],
    pub outputs: &'a mut [&'a mut [f32]],
    pub sidechain: Option<&'a [&'a [f32]]>,
    pub notes: &'a [NoteEvent],
    pub parameters: &'a [OxiParameterEventV1],
    pub transport: Option<TransportInfo>,
}

fn ranges_overlap_len(a: usize, a_len: usize, b: usize, b_len: usize) -> bool {
    a_len > 0 && b_len > 0 && a < b.saturating_add(b_len) && b < a.saturating_add(a_len)
}

fn collect_const_ptrs(
    table: *const *const f32,
    count: usize,
) -> Result<[*const f32; 2], PluginFault> {
    if count == 0 {
        return Ok([std::ptr::null(); 2]);
    }
    if count > 2 || table.is_null() || !table.is_aligned() {
        return Err(PluginFault);
    }
    let mut ptrs = [std::ptr::null(); 2];
    for (i, slot) in ptrs.iter_mut().take(count).enumerate() {
        let ch = unsafe { *table.add(i) };
        if ch.is_null() || !ch.is_aligned() {
            return Err(PluginFault);
        }
        *slot = ch;
    }
    Ok(ptrs)
}

fn collect_mut_ptrs(table: *const *mut f32, count: usize) -> Result<[*mut f32; 2], PluginFault> {
    if count == 0 || count > 2 || table.is_null() || !table.is_aligned() {
        return Err(PluginFault);
    }
    let mut ptrs = [std::ptr::null_mut(); 2];
    for (i, slot) in ptrs.iter_mut().take(count).enumerate() {
        let ch = unsafe { *table.add(i) };
        if ch.is_null() || !ch.is_aligned() {
            return Err(PluginFault);
        }
        *slot = ch;
    }
    Ok(ptrs)
}

unsafe fn slice_from_const<'a>(ptr: *const f32, frames: usize) -> &'a [f32] {
    if frames == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(ptr, frames) }
    }
}

unsafe fn slice_from_mut<'a>(ptr: *mut f32, frames: usize) -> &'a mut [f32] {
    if frames == 0 {
        &mut []
    } else {
        unsafe { slice::from_raw_parts_mut(ptr, frames) }
    }
}

pub(crate) fn with_process_block(
    raw_ptr: *const OxiProcessContextV1,
    meta: &PluginMeta,
    f: impl FnOnce(&mut ProcessBlock<'_>) -> Result<(), PluginFault>,
) -> u32 {
    if raw_ptr.is_null() || !raw_ptr.is_aligned() {
        return 1;
    }
    let struct_size = unsafe { std::ptr::addr_of!((*raw_ptr).struct_size).read() };
    if (struct_size as usize) < size_of::<OxiProcessContextV1>() {
        return 1;
    }
    let raw = unsafe { &*raw_ptr };
    if !raw.sample_rate.is_finite()
        || !(1.0..=768_000.0).contains(&raw.sample_rate)
        || raw.frames > 65_536
    {
        return 1;
    }
    let in_count = meta.input_layout().channels();
    let out_count = meta.output_layout().channels();
    if raw.input_count as usize != in_count || raw.output_count as usize != out_count {
        return 1;
    }
    let sc_count = raw.sidechain_count as usize;
    if sc_count != 0 && (!meta.has_sidechain_input() || sc_count != 2) {
        return 1;
    }
    let (Ok(in_ptrs), Ok(out_ptrs), Ok(sc_ptrs)) = (
        collect_const_ptrs(raw.inputs, in_count),
        collect_mut_ptrs(raw.outputs, out_count),
        collect_const_ptrs(raw.sidechain, sc_count),
    ) else {
        return 1;
    };
    let frames = raw.frames as usize;
    let byte_len = frames.saturating_mul(size_of::<f32>());
    let note_count = raw.note_count as usize;
    let Some(note_bytes) = note_count
        .checked_mul(size_of::<NoteEvent>())
        .filter(|&b| b <= isize::MAX as usize)
    else {
        return 1;
    };
    let param_count = raw.parameter_count as usize;
    if param_count > OXI_MAX_PARAMS {
        return 1;
    }
    let param_bytes = param_count * size_of::<OxiParameterEventV1>();
    if out_count == 2
        && ranges_overlap_len(
            out_ptrs[0] as usize,
            byte_len,
            out_ptrs[1] as usize,
            byte_len,
        )
    {
        return 1;
    }
    for &out_p in &out_ptrs[..out_count] {
        for &in_p in &in_ptrs[..in_count] {
            if ranges_overlap_len(out_p as usize, byte_len, in_p as usize, byte_len) {
                return 1;
            }
        }
        for &sc_p in &sc_ptrs[..sc_count] {
            if ranges_overlap_len(out_p as usize, byte_len, sc_p as usize, byte_len) {
                return 1;
            }
        }
        if note_count > 0
            && ranges_overlap_len(out_p as usize, byte_len, raw.notes as usize, note_bytes)
        {
            return 1;
        }
        if param_count > 0
            && ranges_overlap_len(
                out_p as usize,
                byte_len,
                raw.parameters as usize,
                param_bytes,
            )
        {
            return 1;
        }
    }
    if note_count > 0 && (frames == 0 || raw.notes.is_null() || !raw.notes.is_aligned()) {
        return 1;
    }
    for i in 0..note_count {
        let base = unsafe { raw.notes.add(i) }.cast::<u8>();
        let frame_offset = unsafe { base.cast::<u32>().read() };
        let kind = unsafe { base.add(size_of::<u32>()).cast::<u32>().read() };
        if frame_offset >= raw.frames || kind > 1 {
            return 1;
        }
        let ev = unsafe { &*raw.notes.add(i) };
        if ev.pitch > 127 || !ev.velocity.is_finite() || !(0.0..=1.0).contains(&ev.velocity) {
            return 1;
        }
    }
    let notes = if note_count == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(raw.notes, note_count) }
    };
    if param_count > 0 && (frames == 0 || raw.parameters.is_null() || !raw.parameters.is_aligned())
    {
        return 1;
    }
    let param_len = meta.params_slice().len();
    let parameters = if param_count == 0 {
        &[]
    } else {
        let s = unsafe { slice::from_raw_parts(raw.parameters, param_count) };
        if s.iter().any(|p| {
            p.frame_offset >= raw.frames
                || !p.value.is_finite()
                || p.parameter_index as usize >= param_len
        }) {
            return 1;
        }
        s
    };
    let transport = if raw.transport.is_null() {
        None
    } else if !raw.transport.is_aligned() {
        return 1;
    } else {
        let t_size = unsafe { std::ptr::addr_of!((*raw.transport).struct_size).read() };
        if (t_size as usize) < size_of::<OxiTransportInfoV1>() {
            return 1;
        }
        TransportInfo::from_raw(unsafe { &*raw.transport })
    };
    let in_slices = [
        unsafe { slice_from_const(in_ptrs[0], if in_count > 0 { frames } else { 0 }) },
        unsafe { slice_from_const(in_ptrs[1], if in_count > 1 { frames } else { 0 }) },
    ];
    let mut out_slices = [unsafe { slice_from_mut(out_ptrs[0], frames) }, unsafe {
        slice_from_mut(out_ptrs[1], if out_count > 1 { frames } else { 0 })
    }];
    let sc_slices = [
        unsafe { slice_from_const(sc_ptrs[0], if sc_count == 2 { frames } else { 0 }) },
        unsafe { slice_from_const(sc_ptrs[1], if sc_count == 2 { frames } else { 0 }) },
    ];
    let mut block = ProcessBlock {
        frames,
        sample_rate: raw.sample_rate,
        inputs: &in_slices[..in_count],
        outputs: &mut out_slices[..out_count],
        sidechain: (sc_count == 2).then_some(&sc_slices[..]),
        notes,
        parameters,
        transport,
    };
    match f(&mut block) {
        Ok(()) => 0,
        Err(PluginFault) => 1,
    }
}
