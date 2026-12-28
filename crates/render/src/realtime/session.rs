//! Realtime playback session (03-audio-runtime-spec.md §低延迟和设备,
//! §线程模型与平滑播放). Owns the render worker (buffered mode) or the
//! direct-render callback, the SPSC ring, the output sink, and the device
//! monitor thread. All rebuilds happen on the monitor thread; the control
//! thread only enqueues commands.
//!
//! Threading map:
//!
//! ```text
//! control (N-API)            worker (RT)              HAL callback (RT)
//!  transport/setParameter ──► SpscQueue ──► RenderGraph::process_block
//!  compile ─────────────────► ReplaceGraph        stereo→device layout
//!  getDiagnostics ◄── events ◄── counters          (resample when needed)
//!                                                    │ SpscRing (frames)
//!                                                    ▼
//!                                              ring→output copy,
//!                                              underrun → silence+xruns
//! monitor thread: device events (mpsc) → stop stream → renegotiate →
//!   Reconfigure worker / rebuild direct core → start stream
//! ```

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use oxitone_core::beat::Beat;
use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{DeviceChangePolicy, DeviceRatePolicy, LatencyMode};
use oxitone_io_macos::{
    device_for_uid, AudioWorkgroup, DeviceEvent, PreparedStream, Pull, StreamInfo, StreamRequest,
};
use oxitone_transport::tempo::CompiledTempoMap;

use super::conversion::{build_chain, prime_ring, valid_stream, SRC_SLACK};
use super::diagnostics::{event_codes, DiagnosticEvent, DiagnosticsSnapshot, RtCounters, Severity};
use super::direct::DirectCore;
use super::layout::DeviceLayout;
use super::ring::{SpscQueue, SpscRing, WorkerWake};
use super::sink::{RunningSink, SimulatedSink, SimulatedSinkConfig};
use super::worker::{
    make_buffered_pull, JitterConfig, Reconfig, ResamplerPair, ReturnSlot, TransportCmd,
    TransportMirror, WorkerCore, WorkerMsg,
};
use crate::graph::RenderGraph;
use crate::transport::TransportState;

mod control;
mod monitor;
mod output;
mod start;
use output::OutputTarget;

const COMMAND_QUEUE_CAPACITY: usize = 256;
const EVENT_QUEUE_CAPACITY: usize = 256;

/// Engine options that shape the realtime chain (04-api-contracts.md
/// `EngineOptions`; defaults applied by the caller).
#[derive(Debug, Clone)]
pub struct RealtimeConfig {
    pub render_ahead_blocks: u32,
    pub latency_mode: LatencyMode,
    pub device_rate_policy: DeviceRatePolicy,
    pub device_change_policy: DeviceChangePolicy,
    pub output_device_id: Option<String>,
}

impl Default for RealtimeConfig {
    fn default() -> Self {
        Self {
            render_ahead_blocks: 4,
            latency_mode: LatencyMode::Buffered,
            device_rate_policy: DeviceRatePolicy::AdaptDevice,
            device_change_policy: DeviceChangePolicy::FollowDefault,
            output_device_id: None,
        }
    }
}

/// `getOutputLatency` breakdown (04-api-contracts.md `OutputLatency`).
/// Frames are reported at the project sample rate.
#[derive(Debug, Clone, Copy)]
pub struct OutputLatencyReport {
    pub project_sample_rate: f64,
    /// Active output clock in Hz, including any fractional part.
    pub device_sample_rate: f64,
    pub frames: u64,
    pub seconds: f64,
    pub ring: u64,
    pub resampler: u64,
    pub device_buffer: u64,
    pub safety_offset: u64,
    pub device_latency: u64,
}

/// Failed session start: returns the graph so the engine keeps it.
pub struct SessionStartError {
    pub error: OxitoneError,
    pub graph: Box<RenderGraph>,
}

impl SessionStartError {
    fn new(error: OxitoneError, graph: Box<RenderGraph>) -> Self {
        Self { error, graph }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Buffered,
    Direct,
}

/// A device prepared for streaming (real HAL or simulated).
enum Prepared {
    CoreAudio(PreparedStream),
    Simulated(SimulatedSinkConfig),
}

impl Prepared {
    fn info(&self) -> StreamInfo {
        match self {
            Prepared::CoreAudio(stream) => stream.info().clone(),
            Prepared::Simulated(config) => StreamInfo {
                device: 0,
                sample_rate: config.sample_rate,
                frames_per_slice: config.frames_per_slice,
                channels: config.channels,
                preferred_stereo: None,
                device_latency_frames: config.latency_frames,
                safety_offset_frames: config.safety_offset_frames,
                rate_adapted: false,
                diagnostics: Vec::new(),
            },
        }
    }

    fn io_workgroup(&self) -> Option<AudioWorkgroup> {
        match self {
            Prepared::CoreAudio(stream) => stream.io_workgroup(),
            Prepared::Simulated(_) => None,
        }
    }

    fn start(self, pull: Pull) -> Result<Box<dyn RunningSink>, OxitoneError> {
        match self {
            Prepared::CoreAudio(stream) => {
                let stream = stream.start(pull)?;
                Ok(Box::new(stream))
            }
            Prepared::Simulated(config) => Ok(Box::new(SimulatedSink::start(config, pull)?)),
        }
    }
}

/// Everything shared between the session, worker, callback and monitor.
struct Shared {
    commands: Arc<SpscQueue<WorkerMsg>>,
    retired: Arc<SpscQueue<WorkerMsg>>,
    worker_stop: Arc<AtomicBool>,
    worker_wake: Arc<WorkerWake>,
    worker_events: Arc<SpscQueue<DiagnosticEvent>>,
    callback_events: Arc<SpscQueue<DiagnosticEvent>>,
    counters: Arc<RtCounters>,
    mirror: Arc<TransportMirror>,
    sink: Mutex<Option<Box<dyn RunningSink>>>,
    mode: Mutex<Mode>,
    worker: Mutex<Option<JoinHandle<()>>>,
    return_slot: ReturnSlot,
    /// Ring depth in device-rate frames (0 in direct mode).
    ring_depth_frames: AtomicUsize,
    /// Resampler group delay in project-rate frames (f64 bits).
    resampler_delay_bits: AtomicU64,
    monitor_stop: AtomicBool,
    pending_events: Mutex<Vec<DiagnosticEvent>>,
}

impl Shared {
    fn push_pending(&self, event: DiagnosticEvent) {
        if let Ok(mut pending) = self.pending_events.lock() {
            pending.push(event);
        }
    }

    fn unpark_worker(&self) {
        self.worker_wake.notify_force();
    }

    fn send(&self, msg: WorkerMsg) -> Result<(), OxitoneError> {
        self.commands.push(msg).map_err(|_| {
            self.counters.queue_drops.fetch_add(1, Ordering::Relaxed);
            OxitoneError::new(
                codes::REALTIME_FAULT,
                "realtime command queue is full; retry on the control thread",
            )
        })?;
        self.unpark_worker();
        Ok(())
    }
}

/// Live realtime playback session. Dropping stops the device stream and
/// joins all threads.
pub struct RealtimeSession {
    shared: Arc<Shared>,
    project_sample_rate: f64,
    block_size: usize,
    tempo: Mutex<CompiledTempoMap>,
    // Control-side serialization of parameter sends with accepted graph swaps.
    parameter_slots: Mutex<crate::param_queue::ParameterSlots>,
    channel_ids: Vec<String>,
    /// Kept alive so device listeners can always send.
    _device_event_tx: Sender<DeviceEvent>,
    monitor: Option<JoinHandle<()>>,
    predicted: Mutex<(TransportState, u64)>,
}

fn device_unavailable(message: impl Into<String>) -> OxitoneError {
    OxitoneError::new(codes::DEVICE_UNAVAILABLE, message)
}

/// Spawn the buffered-mode worker. The graph comes back through
/// `shared.return_slot` on shutdown.
#[allow(clippy::too_many_arguments)]
fn spawn_worker(
    shared: &Arc<Shared>,
    graph: Box<RenderGraph>,
    ring: Arc<SpscRing>,
    resampler: Option<Box<ResamplerPair>>,
    dev_block: usize,
    layout: DeviceLayout,
    jitter: Option<JitterConfig>,
    workgroup: Option<AudioWorkgroup>,
) {
    shared.resampler_delay_bits.store(
        resampler
            .as_ref()
            .map(|r| r.group_delay_project_frames())
            .unwrap_or(0.0)
            .to_bits(),
        Ordering::Relaxed,
    );
    let mut core = WorkerCore::new(
        graph,
        ring,
        resampler,
        shared.commands.clone(),
        shared.retired.clone(),
        shared.worker_stop.clone(),
        shared.worker_events.clone(),
        shared.counters.clone(),
        shared.mirror.clone(),
        shared.return_slot.clone(),
        layout,
        dev_block,
    );
    core.set_jitter(jitter);
    core.set_wake(shared.worker_wake.clone());
    core.set_workgroup(workgroup);
    let join = std::thread::Builder::new()
        .name("oxitone-render-worker".into())
        .spawn(move || core.run())
        .expect("failed to spawn render worker");
    shared.worker_wake.register(join.thread().clone());
    *shared.worker.lock().expect("worker mutex") = Some(join);
}

/// Stop the worker (if any) and recover the graph it parked.
fn stop_worker_and_recover(shared: &Arc<Shared>) -> Option<Box<RenderGraph>> {
    shared.worker_stop.store(true, Ordering::Release);
    shared.unpark_worker();
    let join = shared.worker.lock().expect("worker mutex").take();
    if let Some(join) = join {
        let _ = join.join();
    }
    shared.return_slot.lock().expect("return slot").take()
}

impl Drop for RealtimeSession {
    fn drop(&mut self) {
        self.shared.monitor_stop.store(true, Ordering::Relaxed);
        if let Some(monitor) = self.monitor.take() {
            let _ = monitor.join();
        }
        self.shared.worker_stop.store(true, Ordering::Release);
        self.shared.unpark_worker();
        let worker = self.shared.worker.lock().expect("worker mutex").take();
        if let Some(worker) = worker {
            let _ = worker.join();
        }
        let sink = self.shared.sink.lock().expect("sink mutex").take();
        drop(sink);
    }
}
