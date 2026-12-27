//! Realtime-safe `PluginInstance` adapter for C ABI 1.0 plugin instances.

use std::ffi::c_void;
use std::mem::size_of;
use std::sync::{atomic::Ordering, Arc};

use oxitone_core::OxitoneError;
use oxitone_graph::abi_c::{
    OxiParameterEventV1, OxiProcessContextV1, OxiTransportInfoV1, ResetReason, OXI_MAX_PARAMS,
};
use oxitone_graph::{CreateContext, PluginInstance, ProcessContext, TransportInfo};

use super::create::{create_handle, ResourceLease};
use super::{fault, LoadedPlugin};

pub(super) struct CInstance {
    shared: Arc<LoadedPlugin>,
    handle: *mut c_void,
    _lease: ResourceLease,
    mono: Vec<f32>,
    param_buf: Vec<OxiParameterEventV1>,
    max_block: usize,
    latency: u64,
    sync_lookahead: u64,
    faulted: bool,
}

// SAFETY: ownership is exclusive and ABI instances may move between threads.
unsafe impl Send for CInstance {}

impl CInstance {
    pub(super) fn new_v3(
        shared: Arc<LoadedPlugin>,
        ctx: &CreateContext<'_>,
    ) -> Result<Self, OxitoneError> {
        let (handle, lease) = create_handle(&shared, ctx)?;
        let cap = OXI_MAX_PARAMS;
        Ok(Self {
            shared,
            handle,
            _lease: lease,
            mono: Vec::new(),
            param_buf: vec![
                OxiParameterEventV1 {
                    frame_offset: 0,
                    parameter_index: 0,
                    value: 0.0,
                };
                cap
            ],
            max_block: 0,
            latency: 0,
            sync_lookahead: 0,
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
        self.sync_lookahead = self
            .shared
            .entry
            .sync_lookahead_frames
            .map_or(0, |f| unsafe { f(self.handle) });
        if self.sync_lookahead > self.latency {
            return Err(fault("plugin sync_lookahead_frames exceeds latency_frames"));
        }
        self.max_block = block as usize;
        self.mono.resize(self.max_block, 0.0);
        self.faulted = false;
        Ok(())
    }

    fn initial_parameters_applied(&self) -> bool {
        self.shared.descriptor.capabilities.initial_params_in_create
    }

    fn sync_lookahead_frames(&self) -> u64 {
        self.sync_lookahead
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
            || ctx.parameter_events.len() > self.param_buf.len()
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
                    self.mono[n] =
                        oxitone_dsp::gain_pan::stereo_to_mono(ctx.inputs[0][n], ctx.inputs[1][n]);
                }
                inputs[0] = self.mono.as_ptr();
            } else {
                inputs = [ctx.inputs[0].as_ptr(), ctx.inputs[1].as_ptr()];
            }
        }
        for output in ctx.outputs.iter_mut() {
            output[..ctx.frames].fill(0.0);
        }
        let outputs = [ctx.outputs[0].as_mut_ptr(), ctx.outputs[1].as_mut_ptr()];
        for (out, event) in self.param_buf.iter_mut().zip(ctx.parameter_events) {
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
            *out = OxiParameterEventV1 {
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
        let raw_transport = ctx.transport.map(TransportInfo::to_raw);
        let context = OxiProcessContextV1 {
            struct_size: size_of::<OxiProcessContextV1>() as u32,
            frames: ctx.frames as u32,
            sample_rate: ctx.sample_rate,
            inputs: inputs.as_ptr(),
            input_count: input_count as u32,
            outputs: outputs.as_ptr(),
            output_count: output_count as u32,
            notes: ctx.note_events.as_ptr(),
            note_count: ctx.note_events.len() as u32,
            parameters: self.param_buf.as_ptr(),
            parameter_count: ctx.parameter_events.len() as u32,
            sidechain: side_ptrs.as_ptr(),
            sidechain_count: if sidechain.is_some() { 2 } else { 0 },
            transport: raw_transport
                .as_ref()
                .map_or(std::ptr::null(), |t| t as *const OxiTransportInfoV1),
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
