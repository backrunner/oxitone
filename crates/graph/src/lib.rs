//! oxitone-graph — plugin descriptor model, Plugin ABI 1.0 traits, the static
//! plugin registry, snapshot validation, and mixer routing topology. The
//! RenderGraph compiler builds on these foundations; see
//! `.agents/docs/01-architecture.md` (ownership), `08-plugin-abi.md` (ABI),
//! `27-oxp-plugin-standard.md` (OXP 1.0), `02-domain-spec.md` (domain rules)
//! and `04-api-contracts.md` (parameter contracts).

pub mod abi;
pub mod abi_c;
pub mod abi_export;
mod abi_types;
pub mod builtin_params;
pub mod compile;
pub mod control;
pub mod descriptor;
pub mod execution;
pub mod insert_params;
pub mod insert_routes;
pub mod instance_targets;
pub mod midi;
pub mod registry;
pub mod topology;
pub mod validate;

pub use abi::{
    ConfigValidationContext, CreateContext, HostCallbacks, HostContext, NoteEvent, NoteEventKind,
    ParameterEvent, Plugin, PluginInstance, PluginResources, PreparedResource, ProcessContext,
    ResetReason, TransportInfo,
};
pub use compile::{
    compile_plan, AutomationBinding, BindingTarget, ChannelPlan, ClipLoop, CompileOptions,
    CompiledLane, PlanSampleProvider, RenderPlan, SampleClipPlan,
};
pub use descriptor::{
    cached_descriptor, ChannelLayout, PluginCapabilities, PluginDescriptor, PluginKind,
    ResourceKind, ResourceSlotDescriptor, StateSchemaId,
};
pub use oxitone_samples::PreparedSample;
pub use registry::PluginRegistry;
pub use topology::{build_mixer_routing, MixerRouting, RoutingEdge, MASTER_MIXER_CHANNEL_ID};
pub use validate::validate;
