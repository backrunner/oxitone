//! The render-ahead worker (03-audio-runtime-spec.md §线程模型与平滑播放):
//! a dedicated realtime thread renders `RenderGraph` blocks at the project
//! rate, optionally resamples to the device rate (`deviceRatePolicy:
//! 'resample'` or an `adapt-device` fallback), converts to the device
//! channel layout, and pushes whole frames into the SPSC ring. It shares
//! no locks with the control thread — commands arrive over a bounded SPSC
//! queue, diagnostics leave over another, and the worker is woken with
//! `Thread::unpark`.
//!
//! Timing instrumentation (`Instant::now`, block-time histogram,
//! `engineLoad` EMA) lives here and never in the HAL callback.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) use super::conversion::ResamplerPair;
use super::conversion::SRC_SLACK;
use oxitone_io_macos::{AudioWorkgroup, Pull};

use super::diagnostics::{event_codes, DiagnosticEvent, EventProducer, RtCounters, Severity};
use super::layout::DeviceLayout;
use super::ring::{SpscQueue, SpscRing, WorkerWake};
use crate::graph::RenderGraph;

mod block;
mod commands;
mod pull;

pub(super) use commands::{apply_transport, Reconfig, WorkerMsg};
pub use commands::{JitterConfig, TransportCmd, TransportMirror};
pub(super) use pull::make_buffered_pull;

/// Everything the buffered worker needs; assembled on the control thread.
pub(crate) struct WorkerCore {
    graph: Option<Box<RenderGraph>>,
    ring: Arc<SpscRing>,
    resampler: Option<Box<ResamplerPair>>,
    commands: Arc<SpscQueue<WorkerMsg>>,
    retired: Arc<SpscQueue<WorkerMsg>>,
    shutdown: Arc<AtomicBool>,
    events: Arc<SpscQueue<DiagnosticEvent>>,
    counters: Arc<RtCounters>,
    mirror: Arc<TransportMirror>,
    return_slot: ReturnSlot,
    layout: DeviceLayout,
    dev_block_frames: usize,
    block_size: usize,
    deadline: Duration,
    block_left: Vec<f32>,
    block_right: Vec<f32>,
    convert_buf: Vec<f32>,
    resample_buf: Vec<f32>,
    fault_latched: bool,
    load_ema: f64,
    jitter: Option<JitterConfig>,
    wake: Option<Arc<WorkerWake>>,
    workgroup: Option<AudioWorkgroup>,
    workgroup_changed: bool,
}

impl WorkerCore {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        graph: Box<RenderGraph>,
        ring: Arc<SpscRing>,
        resampler: Option<Box<ResamplerPair>>,
        commands: Arc<SpscQueue<WorkerMsg>>,
        retired: Arc<SpscQueue<WorkerMsg>>,
        shutdown: Arc<AtomicBool>,
        events: Arc<SpscQueue<DiagnosticEvent>>,
        counters: Arc<RtCounters>,
        mirror: Arc<TransportMirror>,
        return_slot: ReturnSlot,
        layout: DeviceLayout,
        dev_block_frames: usize,
    ) -> Self {
        graph.controls.activate();
        mirror.store_generation(graph.generation());
        let block_size = graph.block_size();
        let deadline = Duration::from_secs_f64(block_size as f64 / graph.sample_rate());
        Self {
            graph: Some(graph),
            ring,
            resampler,
            commands,
            retired,
            shutdown,
            events,
            counters,
            mirror,
            return_slot,
            layout,
            dev_block_frames,
            block_size,
            deadline,
            block_left: vec![0.0; block_size],
            block_right: vec![0.0; block_size],
            convert_buf: vec![0.0; dev_block_frames * layout.channels],
            resample_buf: vec![0.0; (dev_block_frames + SRC_SLACK) * layout.channels],
            fault_latched: false,
            load_ema: 0.0,
            jitter: None,
            wake: None,
            workgroup: None,
            workgroup_changed: false,
        }
    }

    /// Test/benchmark hook: inject worker-side preemption.
    pub(crate) fn set_jitter(&mut self, jitter: Option<JitterConfig>) {
        self.jitter = jitter;
    }

    /// Attach the shared wakeup token signalled by the HAL pull closure.
    pub(crate) fn set_wake(&mut self, wake: Arc<WorkerWake>) {
        self.wake = Some(wake);
    }

    /// Attach the CoreAudio IO thread Audio Workgroup for the render worker.
    pub(crate) fn set_workgroup(&mut self, workgroup: Option<AudioWorkgroup>) {
        self.workgroup = workgroup;
    }

    fn handle(&mut self, msg: WorkerMsg) {
        match msg {
            WorkerMsg::Metronome(enabled) => {
                if let Some(graph) = self.graph.as_mut() {
                    graph.set_metronome_enabled(enabled);
                }
            }
            WorkerMsg::Transport(cmd) => {
                if let Some(graph) = self.graph.as_mut() {
                    apply_transport(graph, &cmd, &self.mirror);
                }
            }
            WorkerMsg::Param(event) => {
                if let Some(graph) = self.graph.as_mut() {
                    graph.param_queue.accept_reserved(event, graph.generation());
                }
            }
            WorkerMsg::ReplaceGraph(mut graph) => {
                if let Some(old) = self.graph.as_ref() {
                    old.controls.retire();
                    graph.transport.state = old.transport.state;
                    graph.seek(old.transport.cursor);
                    graph.eval_ctx = old.eval_ctx;
                    graph.transport.loop_region = old.transport.loop_region;
                }
                self.fault_latched = false;
                graph.controls.activate();
                let generation = graph.generation();
                let state = graph.state();
                let cursor = graph.transport().cursor;
                if let Some(old) = self.graph.replace(graph) {
                    // The sole producer checked capacity before taking this command.
                    let _ = self.retired.push(WorkerMsg::ReplaceGraph(old));
                }
                self.mirror.store_generation(generation);
                self.mirror.store(state, cursor);
            }
            WorkerMsg::Reconfigure(mut reconfig) => {
                std::mem::swap(&mut self.ring, &mut reconfig.ring);
                std::mem::swap(&mut self.resampler, &mut reconfig.resampler);
                std::mem::swap(&mut self.dev_block_frames, &mut reconfig.dev_block_frames);
                std::mem::swap(&mut self.layout, &mut reconfig.layout);
                std::mem::swap(&mut self.convert_buf, &mut reconfig.convert_buf);
                std::mem::swap(&mut self.resample_buf, &mut reconfig.resample_buf);
                std::mem::swap(&mut self.workgroup, &mut reconfig.workgroup);
                self.workgroup_changed = true;
                let _ = self.retired.push(WorkerMsg::Reconfigure(reconfig));
            }
        }
    }

    pub(super) fn drain_commands(&mut self) {
        for _ in 0..256 {
            if self.retired.is_full() {
                break;
            }
            let Some(msg) = self.commands.pop() else {
                break;
            };
            self.handle(msg);
        }
    }

    /// Device-rate conversion alone can produce a few extra frames. An
    /// unchanged sample rate writes exactly one block and uses the full ring.
    pub(crate) fn has_render_capacity(&self) -> bool {
        let slack = if self.resampler.is_some() {
            SRC_SLACK
        } else {
            0
        };
        self.ring.available_to_write_frames() >= self.dev_block_frames + slack
    }

    /// Worker thread body. Sets FTZ/DAZ, joins the device Audio Workgroup (on
    /// macOS when available), and applies a time-constraint scheduling policy
    /// before entering the loop (03 §CPU 尖峰防线, §线程模型).
    pub(crate) fn run(mut self) {
        oxitone_dsp::ftz::set_ftz_daz(true);
        #[cfg(target_os = "macos")]
        {
            let period = self.deadline;
            let _ = oxitone_io_macos::thread::set_time_constraint(period, period / 2, period);
        }
        let mut jitter_state = self.jitter.map(|j| j.seed.max(1));
        let mut stalled_last = false;
        let mut active_wg = self.workgroup.clone();
        loop {
            let _wg_guard = active_wg.as_ref().and_then(|wg| wg.join());
            self.workgroup_changed = false;
            loop {
                if self.shutdown.load(Ordering::Acquire) {
                    self.park_graph();
                    return;
                }
                self.drain_commands();
                if self.workgroup_changed {
                    break;
                }
                // The resampler can overshoot one block's nominal frame count
                // by a few frames; require the slack up front so the ring
                // write never truncates a block.
                if self.graph.is_some() && self.has_render_capacity() {
                    self.render_block();
                    // Test-only preemption injection (05-performance-and-
                    // benchmarks.md: 注入人工调度抖动模拟抢占).
                    if let (Some(jitter), Some(state)) = (self.jitter, jitter_state.as_mut()) {
                        *state ^= *state >> 12;
                        *state ^= *state << 25;
                        *state ^= *state >> 27;
                        let roll = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
                        let unit = (roll >> 11) as f64 / (1u64 << 53) as f64;
                        if !stalled_last && !self.has_render_capacity() && unit < jitter.probability
                        {
                            stalled_last = true;
                            let extra = self
                                .deadline
                                .mul_f64(jitter.max_extra_periods * (unit / jitter.probability));
                            std::thread::sleep(extra);
                        } else {
                            stalled_last = false;
                        }
                    }
                } else if let Some(wake) = &self.wake {
                    wake.mark_parked();
                    // Re-check after SeqCst store so a concurrent callback pull
                    // or control command can never be lost across park.
                    if self.shutdown.load(Ordering::Acquire)
                        || !self.commands.is_empty()
                        || (self.graph.is_some() && self.has_render_capacity())
                    {
                        wake.clear_parked();
                    } else {
                        std::thread::park_timeout(self.deadline);
                        wake.clear_parked();
                    }
                } else {
                    std::thread::park_timeout(self.deadline / 4);
                }
            }
            drop(_wg_guard);
            active_wg = self.workgroup.clone();
        }
    }

    /// Hand the graph back to the control thread on shutdown (the stream
    /// may have failed to start; the engine keeps the graph).
    fn park_graph(&mut self) {
        if let Ok(mut slot) = self.return_slot.lock() {
            *slot = self.graph.take();
        }
    }
}

/// Graph return channel for the direct-mode rebuild and worker shutdown
/// (locked on control threads only; the callback never touches it).
pub(crate) type ReturnSlot = Arc<Mutex<Option<Box<RenderGraph>>>>;
