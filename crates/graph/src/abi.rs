//! Plugin ABI 1.0 as Rust traits (08-plugin-abi.md, 27-oxp-plugin-standard.md).
//! Statically linked plugins, standalone `.oxp` packages, and dynamically loaded
//! native libraries share this exact unified contract — there is no private
//! built-in path.

use std::collections::BTreeMap;
use std::sync::Arc;

use oxitone_core::OxitoneError;

pub use crate::abi_types::{
    ConfigValidationContext, CreateContext, HostCallbacks, HostContext, InsertLink, NoteEvent,
    NoteEventKind, ParameterEvent, PluginResources, PreparedResource, ProcessContext, ResetReason,
    TransportInfo,
};
use crate::descriptor::PluginDescriptor;

/// A registered plugin factory (built-in, standalone `.oxp`, C ABI 1.0, or VST3).
pub trait Plugin: Send + Sync {
    fn midi_input(&self) -> bool {
        self.descriptor().capabilities.midi_input
    }
    fn midi_output(&self) -> bool {
        self.descriptor().capabilities.midi_output
    }
    /// Static metadata; identical across calls and instances.
    fn descriptor(&self) -> &PluginDescriptor;
    /// Physical routable input buses.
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

    /// Control-only factory specialization before graph validation.
    fn configured_factory(
        &self,
        _host: &HostContext,
        _parameters: &BTreeMap<String, f64>,
        _state: Option<&serde_json::Value>,
    ) -> Result<Option<Arc<dyn Plugin>>, OxitoneError> {
        Ok(None)
    }

    /// Control-thread configuration validation called by `oxitone-graph::validate`.
    fn validate_config(&self, _ctx: &ConfigValidationContext<'_>) -> Result<(), OxitoneError> {
        Ok(())
    }

    /// Create an unconfigured instance. Runs on the control thread; may allocate.
    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance>;

    fn try_create(&self, host: &HostContext) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        Ok(self.create(host))
    }

    /// Control-only structured configuration for native Rust adapters and ABI 1.0 plugins.
    fn try_create_configured(
        &self,
        host: &HostContext,
        _parameters: &BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        if state.is_some() {
            return Err(OxitoneError::new(
                "PluginConfigInvalid",
                "plugin does not accept structured configuration",
            ));
        }
        self.try_create(host)
    }

    /// Control-only creation with both state and prepared host resources.
    fn try_create_with_resources(
        &self,
        host: &HostContext,
        parameters: &BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
        resources: &PluginResources,
    ) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        if !resources.is_empty() {
            return Err(OxitoneError::new(
                "PluginCapabilityUnsupported",
                "plugin does not accept host-prepared resources",
            ));
        }
        self.try_create_configured(host, parameters, state)
    }

    /// Unified ABI 1.0 control-thread instance creation (state + resources + initial params + callbacks).
    fn try_create_v3(
        &self,
        ctx: &CreateContext<'_>,
    ) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        self.try_create_with_resources(ctx.host, ctx.parameters, ctx.state, ctx.resources)
    }
}

/// One running plugin instance.
///
/// Threading contract (01-architecture.md §Plugin model, 08-plugin-abi.md):
/// `prepare` and destruction run on the control thread; `process`, `reset`,
/// `tail_frames`, `latency_frames`, and `sync_lookahead_frames` must be realtime-safe.
pub trait PluginInstance: Send {
    /// Called once when building the channel, before audio processing.
    fn insert_links(&self) -> Vec<InsertLink> {
        Vec::new()
    }

    /// Control-only capture activation before prepare.
    fn configure_midi_output(&mut self, enabled: bool) -> Result<(), OxitoneError> {
        if enabled {
            Err(OxitoneError::new(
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
    ) -> Result<(), OxitoneError> {
        Err(OxitoneError::new(
            "PluginCapabilityUnsupported",
            "no MIDI input",
        ))
    }
    /// Last successful segment's emitted events; cleared on reset/fault.
    fn output_midi(&self) -> (&[crate::midi::MidiEvent], &[u8]) {
        (&[], &[])
    }
    /// Control-only activation of explicit auxiliary inputs before prepare.
    fn configure_input_buses(&mut self, buses: &[usize]) -> Result<(), OxitoneError> {
        if buses.is_empty() {
            Ok(())
        } else {
            Err(OxitoneError::new(
                "PluginCapabilityUnsupported",
                "plugin has no routable auxiliary inputs",
            ))
        }
    }
    /// Preallocated input staging; the host fills it before processing the segment.
    fn input_bus_mut(&mut self, _index: usize) -> Option<[&mut [f32]; 2]> {
        None
    }
    /// Control-only: configured parameters already reached the processor during create/prepare.
    fn initial_parameters_applied(&self) -> bool {
        false
    }
    /// Control-only capability discovery after prepare.
    fn native_control(&self) -> Option<Arc<dyn crate::control::NativeControl>> {
        None
    }
    /// Control-only auxiliary output activation, before prepare. Main bus 0 stays active.
    fn configure_output_buses(&mut self, buses: &[usize]) -> Result<(), OxitoneError> {
        if buses.is_empty() {
            Ok(())
        } else {
            Err(OxitoneError::new(
                "PluginCapabilityUnsupported",
                "plugin has no auxiliary output buses",
            ))
        }
    }
    /// Borrow the last processed auxiliary stereo bus. RT-safe.
    fn output_bus(&self, _index: usize) -> Option<[&[f32]; 2]> {
        None
    }
    /// Isolated instances require the explicit background/offline executor.
    fn requires_isolation(&self) -> bool {
        false
    }

    /// Background/offline only; may wait for an isolated process.
    fn process_isolated(
        &mut self,
        ctx: &mut ProcessContext<'_>,
        _position: &crate::execution::ProcessPosition,
    ) -> Result<(), OxitoneError> {
        self.process(ctx);
        Ok(())
    }

    /// (Re)configure for a new sample rate / maximum block size. Control thread only.
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32);

    fn try_prepare(&mut self, sample_rate: f64, max_block_size: u32) -> Result<(), OxitoneError> {
        self.prepare(sample_rate, max_block_size);
        Ok(())
    }

    /// Render one block. Hard realtime: no allocation, locks, I/O, logging, clocks, or JS.
    fn process(&mut self, ctx: &mut ProcessContext<'_>);

    /// Clear voices and delay lines on seek/loop. Realtime-safe.
    fn reset(&mut self);

    /// Realtime-safe reset carrying an explicit [`ResetReason`].
    fn reset_with_reason(&mut self, _reason: ResetReason) {
        self.reset();
    }

    /// Remaining tail length in frames; only meaningful when `reports_tail` is true.
    fn tail_frames(&self) -> u64;

    /// Processing latency in frames; feeds host PDC; may only change inside `prepare`.
    fn latency_frames(&self) -> u64;

    /// Audio-domain lookahead frames compensating internal delay before beat-locked modulation.
    /// RT-safe; mirrors ABI 1.0 `sync_lookahead_frames`.
    fn sync_lookahead_frames(&self) -> u64 {
        0
    }
}
