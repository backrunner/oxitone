use super::{fault, LoadedPlugin};
use oxitone_core::OxitoneError;
use oxitone_graph::abi_c::{
    OxiHostContextV2, OxiParameterEventV2, OxiProcessContextV2, OxiResourceViewV2, OxiStateViewV2,
    ResetReason, OXI_RESOURCE_OPAQUE_BYTES, OXI_RESOURCE_SAMPLE_PCM,
};
use oxitone_graph::{
    HostContext, PluginInstance, PluginResources, PreparedResource, ProcessContext,
};
use std::ffi::{c_char, c_void, CStr, CString};
use std::mem::size_of;
use std::sync::{atomic::Ordering, Arc};

/// Keeps prepared PCM / opaque buffers and pointer tables alive until after `dispose`.
struct ResourceLease {
    _resources: Vec<PreparedResource>,
    _slot_ids: Vec<CString>,
    _pcm_tables: Vec<Box<[*const f32; 2]>>,
}
// SAFETY: underlying `PreparedResource` arcs and boxed immutable pointer tables never mutate
// and only point into the owned `Arc<PreparedSample>` / `Arc<[u8]>` buffers.
unsafe impl Send for ResourceLease {}

pub(super) struct CInstance {
    shared: Arc<LoadedPlugin>,
    handle: *mut c_void,
    _lease: ResourceLease,
    mono: Vec<f32>,
    max_block: usize,
    latency: u64,
    faulted: bool,
}
// SAFETY: ownership is exclusive and ABI instances may move between threads.
unsafe impl Send for CInstance {}

pub(super) fn run_validate_config(
    shared: &LoadedPlugin,
    state_bytes: &[u8],
    schema_cstr: Option<&CString>,
) -> Result<(), OxitoneError> {
    let Some(validate_fn) = shared.entry.validate_config else {
        return Ok(());
    };
    let view = OxiStateViewV2 {
        bytes: if state_bytes.is_empty() {
            std::ptr::null()
        } else {
            state_bytes.as_ptr()
        },
        len: state_bytes.len() as u64,
        schema: schema_cstr.map_or(std::ptr::null(), |s| s.as_ptr()),
    };
    let mut err_buf = [0 as c_char; 512];
    let status = unsafe { validate_fn(&view, err_buf.as_mut_ptr(), err_buf.len() as u32) };
    if status != 0 {
        err_buf[511] = 0;
        let msg = unsafe { CStr::from_ptr(err_buf.as_ptr()) }
            .to_str()
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or("plugin rejected configuration state");
        return Err(OxitoneError::new("PluginConfigInvalid", msg));
    }
    Ok(())
}

impl CInstance {
    pub(super) fn new_configured(
        shared: Arc<LoadedPlugin>,
        host: &HostContext,
        state: Option<&serde_json::Value>,
        resources: &PluginResources,
    ) -> Result<Self, OxitoneError> {
        let descriptor = &shared.descriptor;
        if state.is_some() && !descriptor.capabilities.supports_state {
            return Err(OxitoneError::new(
                "PluginConfigInvalid",
                "plugin does not accept structured or opaque state",
            ));
        }
        if !resources.is_empty() && !descriptor.capabilities.supports_resources {
            return Err(OxitoneError::new(
                "PluginCapabilityUnsupported",
                "plugin does not accept host-prepared resources",
            ));
        }
        let state_bytes: Vec<u8> = match state {
            Some(value) => serde_json::to_vec(value)
                .map_err(|e| OxitoneError::new("PluginConfigInvalid", e.to_string()))?,
            None => Vec::new(),
        };
        let schema_cstr = descriptor
            .state_schema
            .as_ref()
            .map(|s| CString::new(s.as_str()))
            .transpose()
            .map_err(|_| OxitoneError::new("PluginConfigInvalid", "state schema contains NUL"))?;
        if state.is_some() {
            run_validate_config(&shared, &state_bytes, schema_cstr.as_ref())?;
        }
        let mut owned_resources = Vec::with_capacity(resources.len());
        let mut slot_ids = Vec::with_capacity(resources.len());
        let mut pcm_tables = Vec::with_capacity(resources.len());
        let mut views = Vec::with_capacity(resources.len());
        for (slot, res) in resources {
            let slot_c = CString::new(slot.as_str()).map_err(|_| {
                OxitoneError::new("PluginConfigInvalid", "resource slot id contains NUL")
            })?;
            let view = match res {
                PreparedResource::SamplePcm(sample) => {
                    let chans = sample.channels.len().min(2);
                    let mut ptrs = Box::new([std::ptr::null::<f32>(); 2]);
                    for (c, channel) in sample.channels.iter().take(chans).enumerate() {
                        ptrs[c] = channel.as_ptr();
                    }
                    let pcm_ptr = ptrs.as_ptr();
                    pcm_tables.push(ptrs);
                    OxiResourceViewV2 {
                        slot_id: slot_c.as_ptr(),
                        kind: OXI_RESOURCE_SAMPLE_PCM,
                        channels: chans as u32,
                        frames: sample.frames(),
                        sample_rate: f64::from(sample.sample_rate),
                        pcm_channels: pcm_ptr,
                        bytes: std::ptr::null(),
                        byte_len: 0,
                    }
                }
                PreparedResource::OpaqueBytes(bytes) => OxiResourceViewV2 {
                    slot_id: slot_c.as_ptr(),
                    kind: OXI_RESOURCE_OPAQUE_BYTES,
                    channels: 0,
                    frames: 0,
                    sample_rate: 0.0,
                    pcm_channels: std::ptr::null(),
                    bytes: bytes.as_ptr(),
                    byte_len: bytes.len() as u64,
                },
            };
            slot_ids.push(slot_c);
            owned_resources.push(res.clone());
            views.push(view);
        }
        let context = OxiHostContextV2 {
            struct_size: size_of::<OxiHostContextV2>() as u32,
            sample_rate: host.sample_rate,
            max_block_size: host.max_block_size,
            state: OxiStateViewV2 {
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
            resources: if views.is_empty() {
                std::ptr::null()
            } else {
                views.as_ptr()
            },
            resource_count: views.len() as u32,
        };
        let handle = unsafe { shared.entry.create.unwrap()(&context) };
        if handle.is_null() {
            return Err(fault("plugin create returned null"));
        }
        Ok(Self {
            shared,
            handle,
            _lease: ResourceLease {
                _resources: owned_resources,
                _slot_ids: slot_ids,
                _pcm_tables: pcm_tables,
            },
            mono: Vec::new(),
            max_block: 0,
            latency: 0,
            faulted: false,
        })
    }

    fn mute(&mut self, ctx: &mut ProcessContext<'_>) {
        if !self.faulted {
            self.shared.faults.fetch_add(1, Ordering::Relaxed);
        }
        self.faulted = true;
        for output in ctx.outputs.iter_mut() {
            let n = ctx.frames.min(output.len());
            output[..n].fill(0.0);
        }
    }
}

impl PluginInstance for CInstance {
    fn prepare(&mut self, rate: f64, block: u32) {
        let _ = self.try_prepare(rate, block);
    }
    fn try_prepare(&mut self, rate: f64, block: u32) -> Result<(), OxitoneError> {
        self.max_block = 0;
        if !rate.is_finite() || !(1.0..=768000.0).contains(&rate) || block == 0 || block > 65536 {
            return Err(fault("invalid plugin prepare configuration"));
        }
        let status = unsafe { self.shared.entry.prepare.unwrap()(self.handle, rate, block) };
        if status != 0 {
            return Err(fault("plugin prepare failed"));
        }
        self.latency = unsafe { self.shared.entry.latency_frames.unwrap()(self.handle) };
        if self.latency > rate as u64 * 10 {
            return Err(fault("plugin latency exceeds ten-second budget"));
        }
        self.max_block = block as usize;
        self.mono.resize(self.max_block, 0.0);
        self.faulted = false;
        Ok(())
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        if self.faulted
            || ctx.frames == 0
            || ctx.frames > self.max_block
            || ctx.outputs.iter().any(|o| o.len() < ctx.frames)
            || ctx.inputs.iter().any(|i| i.len() < ctx.frames)
            || ctx
                .sidechain
                .is_some_and(|s| s.iter().any(|i| i.len() < ctx.frames))
            || ctx.note_events.len() > u32::MAX as usize
            || ctx.note_events.iter().any(|e| {
                e.frame_offset as usize >= ctx.frames
                    || !e.velocity.is_finite()
                    || !(0.0..=1.0).contains(&e.velocity)
                    || e.pitch > 127
            })
            || ctx
                .note_events
                .windows(2)
                .any(|e| e[0].frame_offset > e[1].frame_offset)
            || ctx
                .parameter_events
                .windows(2)
                .any(|e| e[0].frame_offset > e[1].frame_offset)
            || ctx.outputs.len() < 2
            || ctx.parameter_events.len() > 256
        {
            self.mute(ctx);
            return;
        }
        let descriptor = &self.shared.descriptor;
        let input_count = descriptor.input_layout.bus_count();
        let output_count = descriptor.output_layout.bus_count();
        let mut inputs = [std::ptr::null(); 2];
        if input_count > 0 {
            if ctx.inputs.len() < 2 {
                self.mute(ctx);
                return;
            }
            if input_count == 1 {
                for n in 0..ctx.frames {
                    self.mono[n] = (ctx.inputs[0][n] + ctx.inputs[1][n]) * 0.5;
                }
                inputs[0] = self.mono.as_ptr();
            } else {
                inputs = [ctx.inputs[0].as_ptr(), ctx.inputs[1].as_ptr()];
            }
        }
        let outputs = [ctx.outputs[0].as_mut_ptr(), ctx.outputs[1].as_mut_ptr()];
        for output in ctx.outputs.iter_mut() {
            output[..ctx.frames].fill(0.0);
        }
        let mut parameters = [OxiParameterEventV2 {
            frame_offset: 0,
            parameter_index: 0,
            value: 0.0,
        }; 256];
        for (out, event) in parameters.iter_mut().zip(ctx.parameter_events) {
            let Some(index) = descriptor
                .parameters
                .iter()
                .position(|p| p.id == event.parameter_id)
            else {
                self.mute(ctx);
                return;
            };
            let spec = &descriptor.parameters[index];
            if event.frame_offset as usize >= ctx.frames
                || !event.value.is_finite()
                || !(spec.min..=spec.max).contains(&event.value)
            {
                self.mute(ctx);
                return;
            }
            *out = OxiParameterEventV2 {
                frame_offset: event.frame_offset,
                parameter_index: index as u32,
                value: event.value,
            };
        }
        let sidechain = ctx
            .sidechain
            .filter(|s| descriptor.capabilities.sidechain_input && s.len() >= 2);
        let side_ptrs = sidechain
            .map(|s| [s[0].as_ptr(), s[1].as_ptr()])
            .unwrap_or([std::ptr::null(); 2]);
        let context = OxiProcessContextV2 {
            struct_size: size_of::<OxiProcessContextV2>() as u32,
            frames: ctx.frames as u32,
            sample_rate: ctx.sample_rate,
            inputs: inputs.as_ptr(),
            input_count: input_count as u32,
            outputs: outputs.as_ptr(),
            output_count: output_count as u32,
            notes: ctx.note_events.as_ptr(),
            note_count: ctx.note_events.len() as u32,
            parameters: parameters.as_ptr(),
            parameter_count: ctx.parameter_events.len() as u32,
            sidechain: side_ptrs.as_ptr(),
            sidechain_count: if sidechain.is_some() { 2 } else { 0 },
        };
        let status = unsafe { self.shared.entry.process.unwrap()(self.handle, &context) };
        let latency = unsafe { self.shared.entry.latency_frames.unwrap()(self.handle) };
        if status != 0
            || latency != self.latency
            || ctx
                .outputs
                .iter()
                .any(|o| o[..ctx.frames].iter().any(|v| !v.is_finite()))
        {
            self.mute(ctx);
            return;
        }
        if output_count == 1 {
            let (left, right) = ctx.outputs.split_at_mut(1);
            right[0][..ctx.frames].copy_from_slice(&left[0][..ctx.frames]);
        }
    }
    fn reset(&mut self) {
        self.reset_with_reason(ResetReason::Flush);
    }
    fn reset_with_reason(&mut self, reason: ResetReason) {
        unsafe { self.shared.entry.reset.unwrap()(self.handle, reason as u32) };
        self.faulted = false;
    }
    fn tail_frames(&self) -> u64 {
        if self.shared.descriptor.capabilities.reports_tail && !self.faulted {
            unsafe { self.shared.entry.tail_frames.unwrap()(self.handle) }
        } else {
            0
        }
    }
    fn latency_frames(&self) -> u64 {
        self.latency
    }
}
impl Drop for CInstance {
    fn drop(&mut self) {
        // Dispose runs FIRST while `_lease` (resource buffers) and `shared` (library) stay live.
        unsafe { self.shared.entry.dispose.unwrap()(self.handle) };
    }
}
