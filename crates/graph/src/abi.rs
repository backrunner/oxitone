//! Plugin ABI v2 as Rust traits (08-plugin-abi.md). Statically linked plugins
//! implement [`Plugin`]; built-in instruments/effects and dynamically
//! loaded `.dylib` plugins share this exact contract — there is no private
//! built-in path. Dynamic loading uses the same semantics through the C ABI.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::descriptor::PluginDescriptor;
pub use oxitone_plugin::abi::{NoteEvent, NoteEventKind, ResetReason};
use oxitone_samples::PreparedSample;

/// Host-prepared immutable resource leased to an ABI v2 plugin instance until after `dispose`.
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
/// and must not write outside them. `note_events` and `parameter_events` are
/// sorted by `frame_offset` (stable for equal offsets). `sidechain` carries
/// the detector input for effects declaring `sidechain_input`; it never
/// enters the bus audio sum.
pub struct ProcessContext<'a> {
    pub frames: usize,
    pub sample_rate: f64,
    pub inputs: &'a [&'a [f32]],
    pub outputs: &'a mut [&'a mut [f32]],
    pub note_events: &'a [NoteEvent],
    pub parameter_events: &'a [ParameterEvent<'a>],
    pub sidechain: Option<&'a [&'a [f32]]>,
}

/// A statically registered plugin factory. Implementations must be cheap to
/// query: `descriptor` borrows immutable metadata from the factory.
pub trait Plugin: Send + Sync {
    fn midi_input(&self) -> bool {
        false
    }
    fn midi_output(&self) -> bool {
        false
    }
    /// Static metadata; identical across calls and instances.
    fn descriptor(&self) -> &PluginDescriptor;
    /// Physical routable input buses. C ABI v1 exposes no auxiliary bus routing.
    fn input_bus_count(&self) -> usize {
        1
    }
    /// Physical instrument output buses, including auxiliary slots. Control-side capability query.
    fn output_bus_count(&self) -> usize {
        1
    }
    /// Whether graph compilation must negotiate per-instance capability tables.
    fn configuration_dependent(&self) -> bool {
        false
    }

    /// Control-only factory specialization before graph validation. Native adapters may negotiate
    /// configuration-dependent capabilities. The returned factory keeps the exact plugin identity.
    fn configured_factory(
        &self,
        _host: &HostContext,
        _parameters: &std::collections::BTreeMap<String, f64>,
        _state: Option<&serde_json::Value>,
    ) -> Result<Option<std::sync::Arc<dyn Plugin>>, oxitone_core::OxitoneError> {
        Ok(None)
    }

    /// Create an instance. Runs on the control thread; may allocate.
    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance>;

    fn try_create(
        &self,
        host: &HostContext,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        Ok(self.create(host))
    }

    /// Control-only structured configuration for native Rust adapters and ABI v2 plugins.
    fn try_create_configured(
        &self,
        host: &HostContext,
        _parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        if state.is_some() {
            return Err(oxitone_core::OxitoneError::new(
                "PluginConfigInvalid",
                "plugin does not accept structured configuration",
            ));
        }
        self.try_create(host)
    }

    /// Control-only creation with both structured/opaque state and prepared host resources (ABI v2).
    fn try_create_with_resources(
        &self,
        host: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
        resources: &PluginResources,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        if !resources.is_empty() {
            return Err(oxitone_core::OxitoneError::new(
                "PluginCapabilityUnsupported",
                "plugin does not accept host-prepared resources",
            ));
        }
        self.try_create_configured(host, parameters, state)
    }
}

/// One running plugin instance.
///
/// Threading contract (01-architecture.md §Plugin model, 08-plugin-abi.md):
/// `prepare` and destruction run on the control thread; `process`, `reset`,
/// `tail_frames`, and `latency_frames` must be realtime-safe.
pub trait PluginInstance: Send {
    /// Control-only capture activation before prepare. C ABI 1 has no MIDI output.
    fn configure_midi_output(&mut self, enabled: bool) -> Result<(), oxitone_core::OxitoneError> {
        if enabled {
            Err(oxitone_core::OxitoneError::new(
                "PluginCapabilityUnsupported",
                "no MIDI output",
            ))
        } else {
            Ok(())
        }
    }
    /// Bounded event staging for the next isolated process segment. No allocation on success.
    fn stage_midi(
        &mut self,
        _events: &[crate::midi::MidiEvent],
        _payload: &[u8],
    ) -> Result<(), oxitone_core::OxitoneError> {
        Err(oxitone_core::OxitoneError::new(
            "PluginCapabilityUnsupported",
            "no MIDI input",
        ))
    }
    /// Last successful segment's emitted events; cleared on reset/fault.
    fn output_midi(&self) -> (&[crate::midi::MidiEvent], &[u8]) {
        (&[], &[])
    }
    /// Control-only activation of explicit auxiliary inputs before prepare.
    fn configure_input_buses(&mut self, buses: &[usize]) -> Result<(), oxitone_core::OxitoneError> {
        if buses.is_empty() {
            Ok(())
        } else {
            Err(oxitone_core::OxitoneError::new(
                "PluginCapabilityUnsupported",
                "plugin has no routable auxiliary inputs",
            ))
        }
    }
    /// Preallocated input staging; the host fills it before processing the segment.
    fn input_bus_mut(&mut self, _index: usize) -> Option<[&mut [f32]; 2]> {
        None
    }
    /// Control-only: configured parameters already reached the processor during prepare.
    /// Such adapters must not receive a duplicate authoring seed on their first audio block.
    fn initial_parameters_applied(&self) -> bool {
        false
    }
    /// Control-only capability discovery after prepare. C ABI v1 exposes no native editor.
    fn native_control(&self) -> Option<std::sync::Arc<dyn crate::control::NativeControl>> {
        None
    }
    /// Control-only auxiliary output activation, before prepare. Main bus 0 stays active.
    fn configure_output_buses(
        &mut self,
        buses: &[usize],
    ) -> Result<(), oxitone_core::OxitoneError> {
        if buses.is_empty() {
            Ok(())
        } else {
            Err(oxitone_core::OxitoneError::new(
                "PluginCapabilityUnsupported",
                "plugin has no auxiliary output buses",
            ))
        }
    }
    /// Borrow the last processed auxiliary stereo bus. RT-safe; lifetime ends before the next mutable call.
    fn output_bus(&self, _index: usize) -> Option<[&[f32]; 2]> {
        None
    }
    /// Isolated instances require the explicit background/offline executor.
    fn requires_isolation(&self) -> bool {
        false
    }

    /// Background/offline only; may wait for an isolated process. Never called by process_block.
    fn process_isolated(
        &mut self,
        ctx: &mut ProcessContext<'_>,
        _position: &crate::execution::ProcessPosition,
    ) -> Result<(), oxitone_core::OxitoneError> {
        self.process(ctx);
        Ok(())
    }

    /// (Re)configure for a new sample rate / maximum block size. Control
    /// thread only; may allocate. All latency changes happen here — changing
    /// `latency_frames` during `process` is a fault. Always called before the
    /// first `process` and after any host configuration change.
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32);

    fn try_prepare(
        &mut self,
        sample_rate: f64,
        max_block_size: u32,
    ) -> Result<(), oxitone_core::OxitoneError> {
        self.prepare(sample_rate, max_block_size);
        Ok(())
    }

    /// Render one block. Runs on the audio thread and is hard realtime:
    /// **no allocation, no locks, no blocking I/O, no logging, no clocks, no
    /// N-API or JS calls**. Only preallocated state may be touched; pointers
    /// from the context must not be retained. Output buses must be fully
    /// written for `frames` samples every call (silence included).
    fn process(&mut self, ctx: &mut ProcessContext<'_>);

    /// Clear voices and delay lines on seek/loop. Realtime-safe: reuse only
    /// preallocated state, with no allocation, deallocation, locks, or I/O.
    fn reset(&mut self);

    /// Realtime-safe reset carrying an explicit [`ResetReason`] (ABI v2).
    fn reset_with_reason(&mut self, _reason: ResetReason) {
        self.reset();
    }

    /// Remaining tail length in frames; used by offline render and graph
    /// swap. Only meaningful when the descriptor sets `reports_tail`;
    /// otherwise the instance is treated as silent immediately after reset.
    fn tail_frames(&self) -> u64;

    /// Processing latency in frames (lookahead, oversampling, …). Feeds the
    /// host's plugin delay compensation; may only change inside `prepare`.
    fn latency_frames(&self) -> u64;

    /// Optional per-block transport beat window `(block_start_beat, block_end_beat, rate_beats)`
    /// provided by the host when beat-synced LFO rate is active. RT-safe.
    fn set_transport_beat(&mut self, _beats: Option<(f64, f64, f64)>) {}

    /// Audio-domain lookahead frames compensating internal delay before LFO gain application.
    fn lfo_lookahead_frames(&self) -> u64 {
        0
    }
}
