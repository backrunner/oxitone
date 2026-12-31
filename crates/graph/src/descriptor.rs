//! Static plugin metadata (01-architecture.md §Plugin model, 08-plugin-abi.md
//! §ABI 1.0). A descriptor is the single source of truth for a plugin's ID,
//! version, channel layout, parameter specs, resource slots, capabilities,
//! and optional structured/opaque state schema.

use std::borrow::Cow;
use std::sync::OnceLock;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{
    ParameterMapping, ParameterSmoothing, ParameterSpec, ParameterUnit, PluginManifest,
    PluginResourceSlotSpec,
};
pub use oxitone_plugin::abi::{OXI_MAX_PARAMS, OXI_MAX_STATIC_RESOURCES};
pub use oxitone_plugin::{ChannelLayout, PluginKind, ResourceKind};

/// Capability flags advertised by the descriptor (ABI 1.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PluginCapabilities {
    /// Accepts a sidechain detector input (e.g. Compressor).
    pub sidechain_input: bool,
    /// Reports a meaningful tail via `tail_frames`; plugins without this flag
    /// are silent immediately after reset/switch.
    pub reports_tail: bool,
    /// Accepts structured or opaque configuration state bytes at create/validate.
    pub supports_state: bool,
    /// Declares named host-prepared resource slots (sample PCM or opaque bytes).
    pub supports_resources: bool,
    /// Exposes a control-thread `migrate_config` upgrade hook.
    pub config_migrate: bool,
    /// Accepts dynamically keyed resource bindings (up to 256, e.g. sample banks).
    pub dynamic_resources: bool,
    /// Passes audio through unmodified with zero latency (e.g. analyzers/visualizers).
    pub audio_passthrough: bool,
    /// Requests a lock-free host `AudioTap` on the insert slot.
    pub audio_tap: bool,
    /// Parameter updates affect UI presentation only and do not rebuild audio graphs.
    pub ui_only_params: bool,
    /// Consumes per-block `TransportInfo` (BPM / beat window / tempo sync) in `process`.
    pub transport_aware: bool,
    /// Accepts MIDI input events.
    pub midi_input: bool,
    /// Emits MIDI output events.
    pub midi_output: bool,
    /// Advises the host to prefer isolated out-of-process execution when supported.
    pub prefer_isolation: bool,
    /// Applies initial parameters passed inside `CreateContext` / `OxiHostContextV1`.
    pub initial_params_in_create: bool,
}

impl PluginCapabilities {
    pub fn to_bits(self) -> u32 {
        use oxitone_plugin::abi::*;
        let mut bits = 0u32;
        if self.sidechain_input {
            bits |= OXI_SIDECHAIN;
        }
        if self.reports_tail {
            bits |= OXI_REPORTS_TAIL;
        }
        if self.supports_state {
            bits |= OXI_SUPPORTS_STATE;
        }
        if self.supports_resources || self.dynamic_resources {
            bits |= OXI_SUPPORTS_RESOURCES;
        }
        if self.config_migrate {
            bits |= OXI_CONFIG_MIGRATE;
        }
        if self.dynamic_resources {
            bits |= OXI_DYNAMIC_RESOURCES;
        }
        if self.audio_passthrough {
            bits |= OXI_AUDIO_PASSTHROUGH;
        }
        if self.audio_tap {
            bits |= OXI_AUDIO_TAP;
        }
        if self.ui_only_params {
            bits |= OXI_UI_ONLY_PARAMS;
        }
        if self.transport_aware {
            bits |= OXI_TRANSPORT_AWARE;
        }
        if self.midi_input {
            bits |= OXI_MIDI_IN;
        }
        if self.midi_output {
            bits |= OXI_MIDI_OUT;
        }
        if self.prefer_isolation {
            bits |= OXI_PREFER_ISOLATION;
        }
        if self.initial_params_in_create {
            bits |= OXI_INITIAL_PARAMS_IN_CREATE;
        }
        bits
    }
}

/// Named host-prepared resource slot declared by a plugin descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceSlotDescriptor {
    pub id: String,
    pub kind: ResourceKind,
    pub required: bool,
}

/// Versioned identifier of a plugin's structured/opaque state schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateSchemaId(pub Cow<'static, str>);

impl StateSchemaId {
    pub const fn new(value: &'static str) -> Self {
        Self(Cow::Borrowed(value))
    }

    pub fn owned(value: String) -> Self {
        Self(Cow::Owned(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Immutable metadata owned by a plugin factory and borrowed by the registry.
#[derive(Debug, Clone)]
pub struct PluginDescriptor {
    pub plugin_id: String,
    pub plugin_version: String,
    pub kind: PluginKind,
    /// Effect input layout; must be `None` for instruments.
    pub input_layout: ChannelLayout,
    pub output_layout: ChannelLayout,
    pub parameters: Vec<ParameterSpec>,
    pub capabilities: PluginCapabilities,
    /// Optional declared host-prepared resource slots (ABI 1.0).
    pub resources: Vec<ResourceSlotDescriptor>,
    /// Declared when the plugin accepts `InstrumentRef.state` / `EffectRef.state`.
    pub state_schema: Option<StateSchemaId>,
    /// Instruments only; `None` for effects.
    pub max_polyphony: Option<u32>,
}

impl PluginDescriptor {
    /// Structural validation applied at registration time. Failures use
    /// `PluginManifestMismatch`: an invalid descriptor is an invalid manifest.
    pub fn validate(&self) -> Result<(), OxitoneError> {
        if self.plugin_id.is_empty() || self.plugin_version.is_empty() {
            return Err(manifest_err(
                "plugin_id and plugin_version must be non-empty",
            ));
        }
        match self.kind {
            PluginKind::Instrument if self.input_layout != ChannelLayout::None => {
                return Err(manifest_err("instruments must declare input_layout none"));
            }
            PluginKind::Effect if self.input_layout == ChannelLayout::None => {
                return Err(manifest_err("effects must declare an input layout"));
            }
            _ => {}
        }
        if self.output_layout == ChannelLayout::None {
            return Err(manifest_err("output_layout must not be none"));
        }
        if self.kind == PluginKind::Effect && self.max_polyphony.is_some() {
            return Err(manifest_err("max_polyphony only applies to instruments"));
        }
        if self.parameters.len() > OXI_MAX_PARAMS {
            return Err(manifest_err("parameter count exceeds ABI 1.0 budget"));
        }
        if self.resources.len() > OXI_MAX_STATIC_RESOURCES {
            return Err(manifest_err(
                "at most 32 static resource slots are supported",
            ));
        }
        for (idx, slot) in self.resources.iter().enumerate() {
            if slot.id.is_empty() {
                return Err(manifest_err("resource slot id must be non-empty"));
            }
            if self.resources[..idx]
                .iter()
                .any(|other| other.id == slot.id)
            {
                return Err(manifest_err(format!(
                    "duplicate resource slot {:?}",
                    slot.id
                )));
            }
        }
        validate_parameter_specs(&self.parameters)?;
        Ok(())
    }

    /// Build a canonical ABI 1.0 [`PluginManifest`] matching this descriptor.
    pub fn to_manifest(&self, min_host_version: &str) -> PluginManifest {
        let caps = self.capabilities;
        let opt = |b: bool| b.then_some(true);
        let layout_str = |l| match l {
            ChannelLayout::None => "none",
            ChannelLayout::Mono => "mono",
            ChannelLayout::Stereo => "stereo",
        };
        let mut parameters = self.parameters.clone();
        for p in &mut parameters {
            p.automation = Some(p.automation.unwrap_or(false));
        }
        let resources = (!self.resources.is_empty()).then(|| {
            self.resources
                .iter()
                .map(|r| PluginResourceSlotSpec {
                    id: r.id.clone(),
                    kind: match r.kind {
                        ResourceKind::SamplePcm => "samplePcm".into(),
                        ResourceKind::OpaqueBytes => "opaqueBytes".into(),
                    },
                    required: r.required,
                })
                .collect()
        });
        PluginManifest {
            plugin_id: self.plugin_id.clone(),
            plugin_version: self.plugin_version.clone(),
            abi_major: oxitone_plugin::abi::ABI_MAJOR,
            abi_minor: oxitone_plugin::abi::ABI_MINOR,
            min_host_version: min_host_version.to_owned(),
            max_host_version_exclusive: None,
            kind: match self.kind {
                PluginKind::Instrument => "instrument".into(),
                PluginKind::Effect => "effect".into(),
            },
            input_layout: layout_str(self.input_layout).into(),
            output_layout: layout_str(self.output_layout).into(),
            parameters,
            sidechain_input: caps.sidechain_input,
            reports_tail: caps.reports_tail,
            supports_state: opt(caps.supports_state || self.state_schema.is_some()),
            supports_resources: opt(caps.supports_resources
                || caps.dynamic_resources
                || !self.resources.is_empty()),
            config_migrate: opt(caps.config_migrate),
            dynamic_resources: opt(caps.dynamic_resources),
            audio_passthrough: opt(caps.audio_passthrough),
            audio_tap: opt(caps.audio_tap),
            ui_only_params: opt(caps.ui_only_params),
            transport_aware: opt(caps.transport_aware),
            midi_input: opt(caps.midi_input),
            midi_output: opt(caps.midi_output),
            prefer_isolation: opt(caps.prefer_isolation),
            initial_params_in_create: opt(caps.initial_params_in_create),
            state_schema: self.state_schema.as_ref().map(|s| s.as_str().to_owned()),
            resources,
            max_polyphony: self.max_polyphony,
        }
    }
}

/// Initialize a static plugin descriptor through a non-generic function
/// pointer so plugins share one `OnceLock::initialize` instantiation.
#[inline(never)]
pub fn cached_descriptor(
    slot: &'static OnceLock<PluginDescriptor>,
    build: fn() -> PluginDescriptor,
) -> &'static PluginDescriptor {
    slot.get_or_init(build)
}

fn manifest_err(message: impl Into<String>) -> OxitoneError {
    OxitoneError::new(codes::PLUGIN_MANIFEST_MISMATCH, message)
}

/// Parameter table rules shared by plugin descriptors and the built-in
/// parameter sets (04-api-contracts.md §ParameterSpec).
pub fn validate_parameter_specs(specs: &[ParameterSpec]) -> Result<(), OxitoneError> {
    for (index, spec) in specs.iter().enumerate() {
        if spec.id.is_empty() {
            return Err(manifest_err(format!("parameter #{index} has an empty id")));
        }
        if specs[..index].iter().any(|other| other.id == spec.id) {
            return Err(manifest_err(format!(
                "duplicate parameter id {:?}",
                spec.id
            )));
        }
        validate_parameter_spec(spec)?;
    }
    Ok(())
}

/// Range/default and unit/mapping combination rules for one spec.
pub fn validate_parameter_spec(spec: &ParameterSpec) -> Result<(), OxitoneError> {
    let id = &spec.id;
    let finite = [spec.min, spec.max, spec.default]
        .iter()
        .all(|v| v.is_finite());
    if !finite {
        return Err(manifest_err(format!(
            "parameter {id:?} range must be finite"
        )));
    }
    if spec.min > spec.max {
        return Err(manifest_err(format!("parameter {id:?} has min > max")));
    }
    if spec.default < spec.min || spec.default > spec.max {
        return Err(manifest_err(format!(
            "parameter {id:?} default is outside min..=max"
        )));
    }
    let is_enum = spec.unit == ParameterUnit::Enum || spec.mapping == Some(ParameterMapping::Enum);
    if is_enum {
        if spec.unit != ParameterUnit::Enum || spec.mapping != Some(ParameterMapping::Enum) {
            return Err(manifest_err(format!(
                "parameter {id:?} must pair unit enum with mapping enum"
            )));
        }
        if spec.min.fract() != 0.0 || spec.max.fract() != 0.0 {
            return Err(manifest_err(format!(
                "parameter {id:?} enum range must use integer steps"
            )));
        }
        if spec.smoothing != ParameterSmoothing::None {
            return Err(manifest_err(format!(
                "parameter {id:?} enum parameters must not smooth"
            )));
        }
    }
    match spec.mapping {
        Some(ParameterMapping::Log) if spec.min <= 0.0 => {
            return Err(manifest_err(format!(
                "parameter {id:?} log mapping requires min > 0"
            )));
        }
        Some(ParameterMapping::Bipolar) if spec.min >= 0.0 || spec.max <= 0.0 => {
            return Err(manifest_err(format!(
                "parameter {id:?} bipolar mapping requires min < 0 < max"
            )));
        }
        _ => {}
    }
    Ok(())
}
