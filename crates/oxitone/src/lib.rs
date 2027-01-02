//! Pure Rust Engine Host SDK for Oxitone projects and plugins.
//!
//! TypeScript (`oxitone` on npm) owns declarative composition (`Project`,
//! `Pattern`, synth helpers, presets, and Source-DAW code writeback). This
//! crate provides the pure-Rust engine host API for loading snapshots or
//! portable `.oxitone` projects, registering plugins (`oxitone-plugin` or
//! native `oxitone_graph::Plugin`), driving realtime/simulated playback,
//! scheduling live parameters, and exporting WAV or MIDI.

mod engine;
mod export;
mod oxp_load;
mod plugins;
mod project_file;
mod transport;

pub use engine::{CompileOptions, Engine};
pub use export::{
    project_clock, resolve_beat_duration, resolve_tempo_span, samples, ProjectClock, TempoSpan,
};
pub use plugins::{PluginDiagnostic, PluginFormat, PluginInfo};
pub use project_file::{LoadedProject, PROJECT_FORMAT_VERSION};
#[cfg(not(target_family = "wasm"))]
pub use transport::{list_output_devices, EngineDiagnostics};
pub use transport::{LoopFrames, PlayRequest, Position, TransportSnapshot};

pub use oxitone_core::wire::{
    self, decode_project_snapshot, encode_project_snapshot, AllowPlugins, AudioBackend,
    AudioExportFormat, DeviceChangePolicy, DeviceRatePolicy, EngineOptions, LatencyMode,
    MetronomeOptions, OxpAssetRef, OxpManifest, OxpPackageFormat, OxpPluginSpec, OxpPresetEntry,
    OxpTargetArtifact, OxpUiSpec, PluginManifest, ProjectSnapshot, RegisterOxpOptions,
    RegisterPluginOptions, RegisteredOxp, RegisteredPlugin, RenderFormatTarget, ResampleQuality,
};
pub use oxitone_core::{codes, Beat, OxitoneError, PROTOCOL_VERSION};
pub use oxitone_graph::{
    ChannelLayout, HostContext, NoteEvent, NoteEventKind, ParameterEvent, Plugin,
    PluginCapabilities, PluginDescriptor, PluginInstance, PluginKind, ProcessContext,
};
#[cfg(not(target_family = "wasm"))]
pub use oxitone_io_macos::OutputDeviceInfo;
pub use oxitone_oxp as oxp;
pub use oxitone_oxp::{inspect_oxp, OxpInspection};
pub use oxitone_plugin::StaticPluginEntry;
#[cfg(not(target_family = "wasm"))]
pub use oxitone_render::inspection::{
    AudioTap, InspectAudioOptions, ProbeNote, Selection as InspectionSelection,
};
pub use oxitone_render::midi::{
    ChannelAssignment, ChannelSource, MidiDiagnostics, MidiExportError, MidiExportOptions,
    MidiExportResult, SkippedAutomation,
};
pub use oxitone_render::plugin_controls;
#[cfg(not(target_family = "wasm"))]
pub use oxitone_render::realtime::{
    event_codes, DiagnosticEvent, DiagnosticsSnapshot, OutputLatencyReport, RtCounters, Severity,
};
#[cfg(target_os = "macos")]
pub use oxitone_render::vst3::{
    Registration as Vst3Registration, RegistrationOptions as Vst3RegistrationOptions,
};
pub use oxitone_render::{
    BitDepth, DitherMode, OutputPolicy, ParameterEventInput, RenderFileReport, RenderOptions,
    RenderPoint, RenderReport, StemMode, TransportState,
};
