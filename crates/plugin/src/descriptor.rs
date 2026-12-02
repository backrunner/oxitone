//! Safe `const`-constructible plugin metadata and sealed static C ABI wrappers.

use std::ffi::CStr;

use crate::abi::{
    OxiParamSpecV1, OxiPluginDescriptorV1, ABI_MAJOR, ABI_MINOR, OXI_EFFECT, OXI_INSTRUMENT,
    OXI_MONO, OXI_NONE, OXI_REPORTS_TAIL, OXI_SIDECHAIN, OXI_STEREO,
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

/// Safe plugin metadata backed by `'static` C strings and parameter slices.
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
    pub(crate) params: &'static [ParamSpec],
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
            params: &[],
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
            params: &[],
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

    pub const fn params(mut self, params: &'static [ParamSpec]) -> Self {
        self.params = params;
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

    pub const fn params_slice(&self) -> &'static [ParamSpec] {
        self.params
    }

    pub(crate) const fn capabilities_bits(&self) -> u32 {
        let sc = if self.sidechain_input {
            OXI_SIDECHAIN
        } else {
            0
        };
        let tail = if self.reports_tail {
            OXI_REPORTS_TAIL
        } else {
            0
        };
        sc | tail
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
            "ABI v1 supports max_polyphony <= 65536"
        );
        assert!(
            self.params.len() <= 256,
            "ABI v1 supports at most 256 parameters"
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
    }

    pub(crate) const fn to_raw_descriptor(
        &self,
        params: *const OxiParamSpecV1,
    ) -> OxiPluginDescriptorV1 {
        self.validate();
        OxiPluginDescriptorV1 {
            abi_major: ABI_MAJOR,
            abi_minor: ABI_MINOR,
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
