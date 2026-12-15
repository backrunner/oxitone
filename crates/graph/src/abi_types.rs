//! Value types and execution contexts shared by Plugin ABI 1.0 traits.

use std::collections::BTreeMap;
use std::sync::Arc;

use oxitone_core::wire::ResampleQuality;
use oxitone_core::Beat;
pub use oxitone_plugin::abi::{NoteEvent, NoteEventKind, ResetReason};
pub use oxitone_plugin::TransportInfo;
use oxitone_samples::PreparedSample;

/// Host-prepared immutable resource leased to an ABI 1.0 plugin instance until after `dispose`.
#[derive(Clone)]
pub enum PreparedResource {
    SamplePcm(Arc<PreparedSample>),
    OpaqueBytes(Arc<[u8]>),
}

pub type PluginResources = BTreeMap<String, PreparedResource>;

/// Host information handed to `Plugin::create`. Carries the host's current
/// audio configuration at creation time; `prepare` is authoritative and is
/// always called before the first `process`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostContext {
    pub sample_rate: f64,
    pub max_block_size: u32,
}

/// Control-thread host callbacks available during ABI 1.0 instance creation.
pub trait HostCallbacks {
    fn resolve_sample(&self, _sample_id: &str) -> Option<Arc<PreparedSample>> {
        None
    }
    fn beat_to_frame(&self, _beat: Beat) -> Option<u64> {
        None
    }
    fn bpm_at_frame(&self, _frame: u64) -> Option<f64> {
        None
    }
    fn tempo_range(&self) -> Option<(f64, f64)> {
        None
    }
}

/// Control-thread creation context carrying all ABI 1.0 configuration inputs.
pub struct CreateContext<'a> {
    pub host: &'a HostContext,
    pub resample_quality: ResampleQuality,
    pub parameters: &'a BTreeMap<String, f64>,
    pub state: Option<&'a serde_json::Value>,
    pub resources: &'a PluginResources,
    pub callbacks: Option<&'a dyn HostCallbacks>,
}

/// Control-thread configuration validation context (used by `oxitone-graph::validate`).
pub struct ConfigValidationContext<'a> {
    pub path: &'a str,
    pub parameters: &'a BTreeMap<String, f64>,
    pub state: Option<&'a serde_json::Value>,
    pub resources: Option<&'a BTreeMap<String, String>>,
    pub sample_frames: &'a dyn Fn(&str) -> Option<u64>,
}

/// Sample-accurate parameter change inside one block. `value` is the physical
/// value in the parameter's declared unit and range; the host has already
/// applied the 0..1 → physical mapping, and the plugin applies its own
/// `ParameterSpec::smoothing` (the ABI does no implicit smoothing).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterEvent<'a> {
    /// Frame offset within the block, `< ProcessContext::frames`.
    pub frame_offset: u32,
    /// Stable parameter ID from the descriptor.
    pub parameter_id: &'a str,
    pub value: f64,
}

/// Per-block processing view. All buffers are non-interleaved `f32` with at
/// least `frames` samples per bus; bus counts match the descriptor's
/// `input_layout`/`output_layout`. All buffers are preallocated and owned by
/// the host: the plugin must not retain the slices beyond the `process` call
/// and must not write outside them.
pub struct ProcessContext<'a> {
    pub frames: usize,
    pub sample_rate: f64,
    pub inputs: &'a [&'a [f32]],
    pub outputs: &'a mut [&'a mut [f32]],
    pub note_events: &'a [NoteEvent],
    pub parameter_events: &'a [ParameterEvent<'a>],
    pub sidechain: Option<&'a [&'a [f32]]>,
    pub transport: Option<TransportInfo>,
}

/// Control-thread declaration of a normalized control mapped to a channel insert.
pub struct InsertLink {
    pub source: String,
    pub initial: f64,
    pub slot: usize,
    pub parameter: String,
    pub from: f64,
    pub to: f64,
}
