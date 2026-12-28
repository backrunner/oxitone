//! Fixed-size worker commands, prepared replacements, and transport state mirror.
use super::{AudioWorkgroup, DeviceLayout, RenderGraph, ResamplerPair, SpscRing};
use crate::{params::QueuedParameterEvent, transport::TransportState};
use oxitone_core::wire::TransportCommandKind;
use std::sync::{
    atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering},
    Arc,
};

/// Transport commands applied by the render thread; audible at the ring
/// horizon (03 §线程模型: 命令在 ring horizon 生效).
#[derive(Debug)]
pub enum TransportCmd {
    Play {
        from: Option<u64>,
        loop_region: Option<(u64, u64)>,
    },
    Pause,
    Stop,
    Seek {
        frame: u64,
    },
}

impl TransportCmd {
    pub fn kind(&self) -> TransportCommandKind {
        match self {
            TransportCmd::Play { .. } => TransportCommandKind::Play,
            TransportCmd::Pause => TransportCommandKind::Pause,
            TransportCmd::Stop => TransportCommandKind::Stop,
            TransportCmd::Seek { .. } => TransportCommandKind::Seek,
        }
    }
}

/// Messages from the control thread to the render thread. `Box` payloads
/// are allocated on the control side; the queue itself is preallocated.
pub enum WorkerMsg {
    Metronome(bool),
    Transport(TransportCmd),
    Param(QueuedParameterEvent),
    ReplaceGraph(Box<RenderGraph>),
    /// New device chain after a hot-swap rebuild (buffered mode).
    Reconfigure(Box<Reconfig>),
}

/// Deterministic worker-preemption injection for tests and the jitter
/// benchmark (05-performance-and-benchmarks.md: 注入人工调度抖动模拟抢占).
/// Never set in production sessions.
#[derive(Debug, Clone, Copy)]
pub struct JitterConfig {
    /// Maximum extra stall as a multiple of the block deadline.
    pub max_extra_periods: f64,
    /// Probability a block gets stalled (0..1).
    pub probability: f64,
    pub seed: u64,
}

/// Buffered-mode device-chain replacement, fully allocated on the
/// control/monitor thread.
pub struct Reconfig {
    pub ring: Arc<SpscRing>,
    pub resampler: Option<Box<ResamplerPair>>,
    pub dev_block_frames: usize,
    pub layout: DeviceLayout,
    pub convert_buf: Vec<f32>,
    pub resample_buf: Vec<f32>,
    pub workgroup: Option<AudioWorkgroup>,
}

/// Control-thread mirror of the render-thread transport, sampled for
/// responses and diagnostics (written by the render thread only).
#[derive(Default)]
pub struct TransportMirror {
    state: AtomicU8,
    cursor: AtomicU64,
    active_generation: AtomicU64,
    /// One-based to keep the default and voice-free blocks unattributed.
    busiest: AtomicUsize,
}

impl TransportMirror {
    pub(crate) fn store(&self, state: TransportState, cursor: u64) {
        let code = match state {
            TransportState::Stopped => 0,
            TransportState::Playing => 1,
            TransportState::Paused => 2,
            TransportState::Rendering => 3,
        };
        self.state.store(code, Ordering::Relaxed);
        self.cursor.store(cursor, Ordering::Relaxed);
    }

    pub(crate) fn store_generation(&self, generation: u64) {
        self.busiest.store(0, Ordering::Release);
        self.active_generation.store(generation, Ordering::Release);
    }

    pub(crate) fn store_busiest(&self, channel: Option<usize>) {
        self.busiest
            .store(channel.map_or(0, |i| i + 1), Ordering::Release);
    }

    /// Sample the slot once without retrying on the callback. The writer
    /// clears the slot before publishing a new generation. Seeing a later
    /// block's slot synchronizes with that publication via the release above.
    pub(crate) fn busiest(&self) -> (u64, Option<usize>) {
        let generation = self.generation();
        let index = self.busiest.load(Ordering::Acquire).checked_sub(1);
        (
            generation,
            index.filter(|_| generation == self.generation()),
        )
    }

    pub fn generation(&self) -> u64 {
        self.active_generation.load(Ordering::Acquire)
    }

    pub fn load(&self) -> (TransportState, u64) {
        let state = match self.state.load(Ordering::Relaxed) {
            1 => TransportState::Playing,
            2 => TransportState::Paused,
            3 => TransportState::Rendering,
            _ => TransportState::Stopped,
        };
        (state, self.cursor.load(Ordering::Relaxed))
    }
}

/// Apply a transport command to the graph and mirror the result. Shared
/// by the buffered worker and the direct-mode callback.
pub(crate) fn apply_transport(
    graph: &mut RenderGraph,
    cmd: &TransportCmd,
    mirror: &TransportMirror,
) {
    match cmd {
        TransportCmd::Play { from, loop_region } => {
            if let Some(frame) = from {
                graph.seek(*frame);
            }
            let cursor = graph.transport().cursor;
            graph.transport_mut().play_from(cursor, *loop_region);
        }
        TransportCmd::Pause => graph.transport_mut().pause(),
        TransportCmd::Stop => {
            graph.transport_mut().stop();
            graph.seek(0);
        }
        TransportCmd::Seek { frame } => graph.seek(*frame),
    }
    mirror.store(graph.state(), graph.transport().cursor);
}
