//! Control- and audio-thread execution context and zero-allocation FFI slicing.

use std::ffi::CStr;
use std::mem::size_of;
use std::slice;

use crate::abi::{
    NoteEvent, OxiHostContextV2, OxiParameterEventV2, OxiProcessContextV2, OxiResourceViewV2,
    ResourceKind, OXI_RESOURCE_OPAQUE_BYTES, OXI_RESOURCE_SAMPLE_PCM,
};
use crate::descriptor::PluginMeta;

/// Prepared resource view borrowed during `Plugin::create`.
#[derive(Debug, Clone)]
pub struct ResourceView<'a> {
    pub slot_id: &'a str,
    pub kind: ResourceKind,
    pub sample_rate: f64,
    pub pcm: Vec<&'a [f32]>,
    pub bytes: &'a [u8],
}

/// Host configuration passed to [`crate::Plugin::create`] (control thread).
#[derive(Debug, Clone)]
pub struct HostContext<'a> {
    pub sample_rate: f64,
    pub max_block_size: u32,
    pub state_bytes: &'a [u8],
    pub state_schema: Option<&'a str>,
    pub resources: Vec<ResourceView<'a>>,
}

impl<'a> HostContext<'a> {
    /// Look up one bound resource slot by ID.
    pub fn resource(&self, slot_id: &str) -> Option<&ResourceView<'a>> {
        self.resources.iter().find(|r| r.slot_id == slot_id)
    }
}

/// Non-fatal failure returned by `prepare` or `process`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginFault;

/// Safe per-block processing view borrowing host-owned non-interleaved buffers.
pub struct ProcessBlock<'a> {
    pub frames: usize,
    pub sample_rate: f64,
    pub inputs: &'a [&'a [f32]],
    pub outputs: &'a mut [&'a mut [f32]],
    pub sidechain: Option<&'a [&'a [f32]]>,
    pub notes: &'a [NoteEvent],
    pub parameters: &'a [OxiParameterEventV2],
}

/// Parse an `OxiHostContextV2` into a safe [`HostContext`] on the control thread.
pub(crate) unsafe fn parse_host_context<'a>(
    raw_ptr: *const OxiHostContextV2,
) -> Option<HostContext<'a>> {
    if raw_ptr.is_null() || !raw_ptr.is_aligned() {
        return None;
    }
    let struct_size = unsafe { std::ptr::addr_of!((*raw_ptr).struct_size).read() };
    if (struct_size as usize) < size_of::<OxiHostContextV2>() {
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
    if raw.resource_count > 32
        || (raw.resource_count > 0 && (raw.resources.is_null() || !raw.resources.is_aligned()))
    {
        return None;
    }
    let mut resources = Vec::with_capacity(raw.resource_count as usize);
    for i in 0..raw.resource_count as usize {
        let r: &OxiResourceViewV2 = unsafe { &*raw.resources.add(i) };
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
            for c in 0..r.channels as usize {
                let ch_ptr = unsafe { *r.pcm_channels.add(c) };
                if r.frames > 0 && (ch_ptr.is_null() || !ch_ptr.is_aligned()) {
                    return None;
                }
                let slice = if r.frames == 0 {
                    &[][..]
                } else {
                    unsafe { slice::from_raw_parts(ch_ptr, r.frames as usize) }
                };
                pcm.push(slice);
            }
        }
        let bytes = if r.byte_len == 0 {
            &[][..]
        } else if r.bytes.is_null() {
            return None;
        } else {
            unsafe { slice::from_raw_parts(r.bytes, r.byte_len as usize) }
        };
        resources.push(ResourceView {
            slot_id,
            kind,
            sample_rate: r.sample_rate,
            pcm,
            bytes,
        });
    }
    Some(HostContext {
        sample_rate: raw.sample_rate,
        max_block_size: raw.max_block_size,
        state_bytes,
        state_schema,
        resources,
    })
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
    raw_ptr: *const OxiProcessContextV2,
    meta: &PluginMeta,
    f: impl FnOnce(&mut ProcessBlock<'_>) -> Result<(), PluginFault>,
) -> u32 {
    if raw_ptr.is_null() || !raw_ptr.is_aligned() {
        return 1;
    }
    let struct_size = unsafe { std::ptr::addr_of!((*raw_ptr).struct_size).read() };
    if (struct_size as usize) < size_of::<OxiProcessContextV2>() {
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
    if param_count > 256 {
        return 1;
    }
    let param_bytes = param_count * size_of::<OxiParameterEventV2>();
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
        let slice = unsafe { slice::from_raw_parts(raw.parameters, param_count) };
        if slice.iter().any(|p| {
            p.frame_offset >= raw.frames
                || !p.value.is_finite()
                || p.parameter_index as usize >= param_len
        }) {
            return 1;
        }
        slice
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
    };
    match f(&mut block) {
        Ok(()) => 0,
        Err(PluginFault) => 1,
    }
}
