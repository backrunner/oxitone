//! Safe `const`-constructible plugin metadata and sealed static C ABI 1.0 wrappers.

use std::ffi::CStr;
mod export;

use crate::abi::{
    OxiResourceSlotSpecV1, ResourceKind, OXI_AUDIO_PASSTHROUGH, OXI_AUDIO_TAP, OXI_CONFIG_MIGRATE,
    OXI_DYNAMIC_RESOURCES, OXI_INITIAL_PARAMS_IN_CREATE, OXI_MIDI_IN, OXI_MIDI_OUT, OXI_MONO,
    OXI_NONE, OXI_PREFER_ISOLATION, OXI_REPORTS_TAIL, OXI_SIDECHAIN, OXI_STEREO,
    OXI_SUPPORTS_RESOURCES, OXI_SUPPORTS_STATE, OXI_TRANSPORT_AWARE, OXI_UI_ONLY_PARAMS,
};
use crate::param::ParamSpec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginKind {
    Instrument,
    Effect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLayout {
    None,
    Mono,
    Stereo,
}

impl ChannelLayout {
    pub const fn channels(self) -> usize {
        match self {
            ChannelLayout::None => 0,
            ChannelLayout::Mono => 1,
            ChannelLayout::Stereo => 2,
        }
    }

    pub const fn bus_count(self) -> usize {
        self.channels()
    }

    pub(crate) const fn to_raw(self) -> u32 {
        match self {
            ChannelLayout::None => OXI_NONE,
            ChannelLayout::Mono => OXI_MONO,
            ChannelLayout::Stereo => OXI_STEREO,
        }
    }
}

/// Safe resource slot specification backed by `&'static CStr`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceSlotSpec {
    pub(crate) id: &'static CStr,
    pub(crate) kind: ResourceKind,
    pub(crate) required: bool,
}

impl ResourceSlotSpec {
    pub const fn sample_pcm(id: &'static CStr, required: bool) -> Self {
        Self {
            id,
            kind: ResourceKind::SamplePcm,
            required,
        }
    }

    pub const fn opaque_bytes(id: &'static CStr, required: bool) -> Self {
        Self {
            id,
            kind: ResourceKind::OpaqueBytes,
            required,
        }
    }

    pub const fn id(&self) -> &'static CStr {
        self.id
    }

    pub const fn kind(&self) -> ResourceKind {
        self.kind
    }

    pub const fn is_required(&self) -> bool {
        self.required
    }

    pub(crate) const fn to_raw(&self) -> OxiResourceSlotSpecV1 {
        assert!(
            !self.id.to_bytes().is_empty(),
            "resource slot id must be non-empty"
        );
        assert!(
            std::str::from_utf8(self.id.to_bytes()).is_ok(),
            "resource slot id must be valid UTF-8"
        );
        OxiResourceSlotSpecV1 {
            id: self.id.as_ptr(),
            kind: self.kind as u32,
            required: if self.required { 1 } else { 0 },
        }
    }
}

/// Safe plugin metadata backed by `'static` C strings and parameter/resource slices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PluginMeta {
    pub(crate) plugin_id: &'static CStr,
    pub(crate) plugin_version: &'static CStr,
    pub(crate) min_host_version: &'static CStr,
    pub(crate) max_host_version_exclusive: Option<&'static CStr>,
    pub(crate) kind: PluginKind,
    pub(crate) input_layout: ChannelLayout,
    pub(crate) output_layout: ChannelLayout,
    pub(crate) max_polyphony: u32,
    pub(crate) capabilities: u32,
    pub(crate) state_schema: Option<&'static CStr>,
    pub(crate) params: &'static [ParamSpec],
    pub(crate) resources: &'static [ResourceSlotSpec],
}

impl PluginMeta {
    pub const fn instrument(
        plugin_id: &'static CStr,
        plugin_version: &'static CStr,
        output_layout: ChannelLayout,
    ) -> Self {
        Self {
            plugin_id,
            plugin_version,
            min_host_version: c"0.1.0",
            max_host_version_exclusive: None,
            kind: PluginKind::Instrument,
            input_layout: ChannelLayout::None,
            output_layout,
            max_polyphony: 0,
            capabilities: 0,
            state_schema: None,
            params: &[],
            resources: &[],
        }
    }

    pub const fn effect(
        plugin_id: &'static CStr,
        plugin_version: &'static CStr,
        input_layout: ChannelLayout,
        output_layout: ChannelLayout,
    ) -> Self {
        Self {
            plugin_id,
            plugin_version,
            min_host_version: c"0.1.0",
            max_host_version_exclusive: None,
            kind: PluginKind::Effect,
            input_layout,
            output_layout,
            max_polyphony: 0,
            capabilities: 0,
            state_schema: None,
            params: &[],
            resources: &[],
        }
    }

    const fn set_cap(mut self, bit: u32, enabled: bool) -> Self {
        if enabled {
            self.capabilities |= bit;
        } else {
            self.capabilities &= !bit;
        }
        self
    }

    pub const fn min_host_version(mut self, version: &'static CStr) -> Self {
        self.min_host_version = version;
        self
    }

    /// Optional manifest-only upper bound. This does not change the C ABI entry.
    pub const fn max_host_version_exclusive(mut self, version: &'static CStr) -> Self {
        self.max_host_version_exclusive = Some(version);
        self
    }

    pub const fn max_polyphony(mut self, polyphony: u32) -> Self {
        self.max_polyphony = polyphony;
        self
    }

    pub const fn sidechain_input(self, enabled: bool) -> Self {
        self.set_cap(OXI_SIDECHAIN, enabled)
    }

    pub const fn reports_tail(self, enabled: bool) -> Self {
        self.set_cap(OXI_REPORTS_TAIL, enabled)
    }

    pub const fn state_schema(mut self, schema: &'static CStr) -> Self {
        self.capabilities |= OXI_SUPPORTS_STATE;
        self.state_schema = Some(schema);
        self
    }

    pub const fn config_migrate(self, enabled: bool) -> Self {
        self.set_cap(OXI_CONFIG_MIGRATE, enabled)
    }

    pub const fn dynamic_resources(self, enabled: bool) -> Self {
        self.set_cap(OXI_DYNAMIC_RESOURCES | OXI_SUPPORTS_RESOURCES, enabled)
    }

    pub const fn audio_passthrough(self, enabled: bool) -> Self {
        self.set_cap(OXI_AUDIO_PASSTHROUGH, enabled)
    }

    pub const fn audio_tap(self, enabled: bool) -> Self {
        self.set_cap(OXI_AUDIO_TAP, enabled)
    }

    pub const fn ui_only_params(self, enabled: bool) -> Self {
        self.set_cap(OXI_UI_ONLY_PARAMS, enabled)
    }

    pub const fn transport_aware(self, enabled: bool) -> Self {
        self.set_cap(OXI_TRANSPORT_AWARE, enabled)
    }

    pub const fn midi_input(self, enabled: bool) -> Self {
        self.set_cap(OXI_MIDI_IN, enabled)
    }

    pub const fn midi_output(self, enabled: bool) -> Self {
        self.set_cap(OXI_MIDI_OUT, enabled)
    }

    pub const fn prefer_isolation(self, enabled: bool) -> Self {
        self.set_cap(OXI_PREFER_ISOLATION, enabled)
    }

    pub const fn initial_params_in_create(self, enabled: bool) -> Self {
        self.set_cap(OXI_INITIAL_PARAMS_IN_CREATE, enabled)
    }

    pub const fn params(mut self, params: &'static [ParamSpec]) -> Self {
        self.params = params;
        self
    }

    pub const fn resources(mut self, resources: &'static [ResourceSlotSpec]) -> Self {
        self.resources = resources;
        if !resources.is_empty() {
            self.capabilities |= OXI_SUPPORTS_RESOURCES;
        }
        self
    }
}
