//! Safe `const`-constructible plugin metadata and sealed static C ABI v2 wrappers.

use std::ffi::CStr;
use std::mem::size_of;
use std::ptr;

use crate::abi::{
    OxiParamSpecV2, OxiPluginDescriptorV2, OxiResourceSlotSpecV2, ResourceKind, ABI_MAJOR,
    ABI_MINOR, OXI_CONFIG_MIGRATE, OXI_EFFECT, OXI_INSTRUMENT, OXI_MONO, OXI_NONE,
    OXI_REPORTS_TAIL, OXI_SIDECHAIN, OXI_STEREO, OXI_SUPPORTS_RESOURCES, OXI_SUPPORTS_STATE,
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

    pub(crate) const fn to_raw(&self) -> OxiResourceSlotSpecV2 {
        assert!(
            !self.id.to_bytes().is_empty(),
            "resource slot id must be non-empty"
        );
        assert!(
            std::str::from_utf8(self.id.to_bytes()).is_ok(),
            "resource slot id must be valid UTF-8"
        );
        OxiResourceSlotSpecV2 {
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
    pub(crate) kind: PluginKind,
    pub(crate) input_layout: ChannelLayout,
    pub(crate) output_layout: ChannelLayout,
    pub(crate) max_polyphony: u32,
    pub(crate) sidechain_input: bool,
    pub(crate) reports_tail: bool,
    pub(crate) supports_state: bool,
    pub(crate) config_migrate: bool,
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
            kind: PluginKind::Instrument,
            input_layout: ChannelLayout::None,
            output_layout,
            max_polyphony: 0,
            sidechain_input: false,
            reports_tail: false,
            supports_state: false,
            config_migrate: false,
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
            kind: PluginKind::Effect,
            input_layout,
            output_layout,
            max_polyphony: 0,
            sidechain_input: false,
            reports_tail: false,
            supports_state: false,
            config_migrate: false,
            state_schema: None,
            params: &[],
            resources: &[],
        }
    }

    pub const fn min_host_version(mut self, version: &'static CStr) -> Self {
        self.min_host_version = version;
        self
    }

    pub const fn max_polyphony(mut self, polyphony: u32) -> Self {
        self.max_polyphony = polyphony;
        self
    }

    pub const fn sidechain_input(mut self, enabled: bool) -> Self {
        self.sidechain_input = enabled;
        self
    }

    pub const fn reports_tail(mut self, enabled: bool) -> Self {
        self.reports_tail = enabled;
        self
    }

    pub const fn state_schema(mut self, schema: &'static CStr) -> Self {
        self.supports_state = true;
        self.state_schema = Some(schema);
        self
    }

    pub const fn config_migrate(mut self, enabled: bool) -> Self {
        self.config_migrate = enabled;
        self
    }

    pub const fn params(mut self, params: &'static [ParamSpec]) -> Self {
        self.params = params;
        self
    }

    pub const fn resources(mut self, resources: &'static [ResourceSlotSpec]) -> Self {
        self.resources = resources;
        self
    }

    pub const fn plugin_id(&self) -> &'static CStr {
        self.plugin_id
    }

    pub const fn plugin_version(&self) -> &'static CStr {
        self.plugin_version
    }

    pub const fn min_host_version_cstr(&self) -> &'static CStr {
        self.min_host_version
    }

    pub const fn kind(&self) -> PluginKind {
        self.kind
    }

    pub const fn input_layout(&self) -> ChannelLayout {
        self.input_layout
    }

    pub const fn output_layout(&self) -> ChannelLayout {
        self.output_layout
    }

    pub const fn max_polyphony_value(&self) -> u32 {
        self.max_polyphony
    }

    pub const fn has_sidechain_input(&self) -> bool {
        self.sidechain_input
    }

    pub const fn has_reports_tail(&self) -> bool {
        self.reports_tail
    }

    pub const fn has_supports_state(&self) -> bool {
        self.supports_state
    }

    pub const fn has_supports_resources(&self) -> bool {
        !self.resources.is_empty()
    }

    pub const fn has_config_migrate(&self) -> bool {
        self.config_migrate
    }

    pub const fn state_schema_cstr(&self) -> Option<&'static CStr> {
        self.state_schema
    }

    pub const fn params_slice(&self) -> &'static [ParamSpec] {
        self.params
    }

    pub const fn resources_slice(&self) -> &'static [ResourceSlotSpec] {
        self.resources
    }

    pub(crate) const fn capabilities_bits(&self) -> u32 {
        let mut bits = 0;
        if self.sidechain_input {
            bits |= OXI_SIDECHAIN;
        }
        if self.reports_tail {
            bits |= OXI_REPORTS_TAIL;
        }
        if self.supports_state {
            bits |= OXI_SUPPORTS_STATE;
        }
        if !self.resources.is_empty() {
            bits |= OXI_SUPPORTS_RESOURCES;
        }
        if self.config_migrate {
            bits |= OXI_CONFIG_MIGRATE;
        }
        bits
    }

    pub(crate) const fn validate(&self) {
        assert!(
            !self.plugin_id.to_bytes().is_empty(),
            "plugin_id must be non-empty"
        );
        assert!(
            std::str::from_utf8(self.plugin_id.to_bytes()).is_ok(),
            "plugin_id must be valid UTF-8"
        );
        assert!(
            !self.plugin_version.to_bytes().is_empty(),
            "plugin_version must be non-empty"
        );
        assert!(
            std::str::from_utf8(self.plugin_version.to_bytes()).is_ok(),
            "plugin_version must be valid UTF-8"
        );
        assert!(
            !self.min_host_version.to_bytes().is_empty(),
            "min_host_version must be non-empty"
        );
        assert!(
            std::str::from_utf8(self.min_host_version.to_bytes()).is_ok(),
            "min_host_version must be valid UTF-8"
        );
        if let Some(schema) = self.state_schema {
            assert!(
                !schema.to_bytes().is_empty(),
                "state_schema must be non-empty"
            );
            assert!(
                std::str::from_utf8(schema.to_bytes()).is_ok(),
                "state_schema must be valid UTF-8"
            );
        }
        match self.kind {
            PluginKind::Instrument => {
                assert!(
                    matches!(self.input_layout, ChannelLayout::None),
                    "instruments must declare ChannelLayout::None for input"
                );
            }
            PluginKind::Effect => {
                assert!(
                    !matches!(self.input_layout, ChannelLayout::None),
                    "effects must declare a non-empty input layout"
                );
                assert!(
                    self.max_polyphony == 0,
                    "effects must not declare max_polyphony"
                );
            }
        }
        assert!(
            !matches!(self.output_layout, ChannelLayout::None),
            "output_layout must not be ChannelLayout::None"
        );
        assert!(
            self.max_polyphony <= 65_536,
            "ABI v2 supports max_polyphony <= 65536"
        );
        assert!(
            self.params.len() <= 256,
            "ABI v2 supports at most 256 parameters"
        );
        assert!(
            self.resources.len() <= 32,
            "ABI v2 supports at most 32 resource slots"
        );
        let mut i = 0;
        while i < self.params.len() {
            let mut j = 0;
            while j < i {
                assert!(
                    !bytes_equal(self.params[i].id.to_bytes(), self.params[j].id.to_bytes()),
                    "duplicate parameter id"
                );
                j += 1;
            }
            i += 1;
        }
        let mut r = 0;
        while r < self.resources.len() {
            let mut k = 0;
            while k < r {
                assert!(
                    !bytes_equal(
                        self.resources[r].id.to_bytes(),
                        self.resources[k].id.to_bytes()
                    ),
                    "duplicate resource slot id"
                );
                k += 1;
            }
            r += 1;
        }
    }

    pub(crate) const fn to_raw_descriptor(
        &self,
        params: *const OxiParamSpecV2,
        resources: *const OxiResourceSlotSpecV2,
    ) -> OxiPluginDescriptorV2 {
        self.validate();
        OxiPluginDescriptorV2 {
            abi_major: ABI_MAJOR,
            abi_minor: ABI_MINOR,
            struct_size: size_of::<OxiPluginDescriptorV2>() as u32,
            plugin_id: self.plugin_id.as_ptr(),
            plugin_version: self.plugin_version.as_ptr(),
            kind: match self.kind {
                PluginKind::Instrument => OXI_INSTRUMENT,
                PluginKind::Effect => OXI_EFFECT,
            },
            input_layout: self.input_layout.to_raw(),
            output_layout: self.output_layout.to_raw(),
            capabilities: self.capabilities_bits(),
            params,
            param_count: self.params.len() as u32,
            resources,
            resource_count: self.resources.len() as u32,
            state_schema: match self.state_schema {
                Some(s) => s.as_ptr(),
                None => ptr::null(),
            },
            max_polyphony: self.max_polyphony,
        }
    }
}

const fn bytes_equal(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}
