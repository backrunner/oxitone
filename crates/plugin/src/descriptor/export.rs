//! Static metadata access, validation and projection to ABI 1.0.
use super::{ChannelLayout, PluginKind, PluginMeta, ResourceSlotSpec};
use crate::abi::{
    OxiParamSpecV1, OxiPluginDescriptorV1, OxiResourceSlotSpecV1, ABI_MAJOR, ABI_MINOR,
    OXI_AUDIO_PASSTHROUGH, OXI_AUDIO_TAP, OXI_CONFIG_MIGRATE, OXI_DYNAMIC_RESOURCES, OXI_EFFECT,
    OXI_INITIAL_PARAMS_IN_CREATE, OXI_INSTRUMENT, OXI_MAX_PARAMS, OXI_MAX_STATIC_RESOURCES,
    OXI_MIDI_IN, OXI_MIDI_OUT, OXI_PREFER_ISOLATION, OXI_REPORTS_TAIL, OXI_SIDECHAIN,
    OXI_SUPPORTS_RESOURCES, OXI_SUPPORTS_STATE, OXI_TRANSPORT_AWARE, OXI_UI_ONLY_PARAMS,
};
use crate::param::ParamSpec;
use std::ffi::CStr;
use std::mem::size_of;
use std::ptr;

impl PluginMeta {
    pub const fn plugin_id(&self) -> &'static CStr {
        self.plugin_id
    }
    pub const fn plugin_version(&self) -> &'static CStr {
        self.plugin_version
    }
    pub const fn min_host_version_cstr(&self) -> &'static CStr {
        self.min_host_version
    }
    pub const fn max_host_version_exclusive_cstr(&self) -> Option<&'static CStr> {
        self.max_host_version_exclusive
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
    pub const fn has_cap(&self, bit: u32) -> bool {
        (self.capabilities_bits() & bit) != 0
    }
    pub const fn has_sidechain_input(&self) -> bool {
        self.has_cap(OXI_SIDECHAIN)
    }
    pub const fn has_reports_tail(&self) -> bool {
        self.has_cap(OXI_REPORTS_TAIL)
    }
    pub const fn has_supports_state(&self) -> bool {
        self.has_cap(OXI_SUPPORTS_STATE)
    }
    pub const fn has_supports_resources(&self) -> bool {
        self.has_cap(OXI_SUPPORTS_RESOURCES)
    }
    pub const fn has_config_migrate(&self) -> bool {
        self.has_cap(OXI_CONFIG_MIGRATE)
    }
    pub const fn has_dynamic_resources(&self) -> bool {
        self.has_cap(OXI_DYNAMIC_RESOURCES)
    }
    pub const fn has_audio_passthrough(&self) -> bool {
        self.has_cap(OXI_AUDIO_PASSTHROUGH)
    }
    pub const fn has_audio_tap(&self) -> bool {
        self.has_cap(OXI_AUDIO_TAP)
    }
    pub const fn has_ui_only_params(&self) -> bool {
        self.has_cap(OXI_UI_ONLY_PARAMS)
    }
    pub const fn has_transport_aware(&self) -> bool {
        self.has_cap(OXI_TRANSPORT_AWARE)
    }
    pub const fn has_midi_input(&self) -> bool {
        self.has_cap(OXI_MIDI_IN)
    }
    pub const fn has_midi_output(&self) -> bool {
        self.has_cap(OXI_MIDI_OUT)
    }
    pub const fn has_prefer_isolation(&self) -> bool {
        self.has_cap(OXI_PREFER_ISOLATION)
    }
    pub const fn has_initial_params_in_create(&self) -> bool {
        self.has_cap(OXI_INITIAL_PARAMS_IN_CREATE)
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
        let mut bits = self.capabilities;
        if !self.resources.is_empty() || (bits & OXI_DYNAMIC_RESOURCES) != 0 {
            bits |= OXI_SUPPORTS_RESOURCES;
        }
        bits
    }

    pub(crate) const fn validate(&self) {
        assert_utf8_non_empty(self.plugin_id, "plugin_id");
        assert_utf8_non_empty(self.plugin_version, "plugin_version");
        assert_utf8_non_empty(self.min_host_version, "min_host_version");
        if let Some(max) = self.max_host_version_exclusive {
            assert_utf8_non_empty(max, "max_host_version_exclusive");
        }
        if let Some(schema) = self.state_schema {
            assert_utf8_non_empty(schema, "state_schema");
        }
        match self.kind {
            PluginKind::Instrument => assert!(
                matches!(self.input_layout, ChannelLayout::None),
                "instruments must declare ChannelLayout::None for input"
            ),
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
        assert!(self.max_polyphony <= 65_536, "max_polyphony <= 65536");
        assert!(
            self.params.len() <= OXI_MAX_PARAMS,
            "ABI 1.0 parameter budget exceeded"
        );
        assert!(
            self.resources.len() <= OXI_MAX_STATIC_RESOURCES,
            "ABI 1.0 supports at most 32 static resource slots"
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
        params: *const OxiParamSpecV1,
        resources: *const OxiResourceSlotSpecV1,
    ) -> OxiPluginDescriptorV1 {
        self.validate();
        OxiPluginDescriptorV1 {
            abi_major: ABI_MAJOR,
            abi_minor: ABI_MINOR,
            struct_size: size_of::<OxiPluginDescriptorV1>() as u32,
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

const fn assert_utf8_non_empty(cstr: &CStr, _field: &str) {
    assert!(!cstr.to_bytes().is_empty(), "field must be non-empty");
    assert!(
        std::str::from_utf8(cstr.to_bytes()).is_ok(),
        "field must be valid UTF-8"
    );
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
