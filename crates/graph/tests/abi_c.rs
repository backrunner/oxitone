use std::ffi::CString;
use std::mem::size_of;

use oxitone_graph::abi_c::{
    descriptor_from_c, OxiParamSpecV1, OxiPluginDescriptorV1, OxiResourceSlotSpecV1, ABI_MAJOR,
    OXI_AUDIO_PASSTHROUGH, OXI_AUDIO_TAP, OXI_DYNAMIC_RESOURCES, OXI_RESOURCE_SAMPLE_PCM,
    OXI_SUPPORTS_RESOURCES, OXI_SUPPORTS_STATE, OXI_TRANSPORT_AWARE, OXI_UI_ONLY_PARAMS,
};

#[test]
fn valid_c_descriptor_converts_and_validates() {
    let id = CString::new("gain").unwrap();
    let label = CString::new("Gain").unwrap();
    let slot_id = CString::new("impulse").unwrap();
    let schema = CString::new("example.effect.state@1").unwrap();
    let plugin_id = CString::new("example.effect").unwrap();
    let version = CString::new("1.0.0").unwrap();
    let param = OxiParamSpecV1 {
        id: id.as_ptr(),
        label: label.as_ptr(),
        unit: 0,
        min: 0.0,
        max: 1.0,
        default_value: 1.0,
        smoothing: 1,
        rate: 0,
        automation: 1,
        mapping: 0,
    };
    let resource = OxiResourceSlotSpecV1 {
        id: slot_id.as_ptr(),
        kind: OXI_RESOURCE_SAMPLE_PCM,
        required: 1,
    };
    let raw = OxiPluginDescriptorV1 {
        abi_major: ABI_MAJOR,
        abi_minor: 0,
        struct_size: size_of::<OxiPluginDescriptorV1>() as u32,
        plugin_id: plugin_id.as_ptr(),
        plugin_version: version.as_ptr(),
        kind: 1,
        input_layout: 2,
        output_layout: 2,
        capabilities: OXI_SUPPORTS_STATE
            | OXI_SUPPORTS_RESOURCES
            | OXI_DYNAMIC_RESOURCES
            | OXI_TRANSPORT_AWARE
            | OXI_AUDIO_PASSTHROUGH
            | OXI_AUDIO_TAP
            | OXI_UI_ONLY_PARAMS,
        params: &param,
        param_count: 1,
        resources: &resource,
        resource_count: 1,
        state_schema: schema.as_ptr(),
        max_polyphony: 0,
    };
    let descriptor = unsafe { descriptor_from_c(&raw) }.unwrap();
    assert_eq!(descriptor.plugin_id, "example.effect");
    assert_eq!(descriptor.parameters[0].id, "gain");
    assert_eq!(descriptor.resources.len(), 1);
    assert_eq!(descriptor.resources[0].id, "impulse");
    assert!(descriptor.capabilities.dynamic_resources);
    assert!(descriptor.capabilities.transport_aware);
    assert!(descriptor.capabilities.audio_passthrough);
    assert!(descriptor.capabilities.audio_tap);
    assert!(descriptor.capabilities.ui_only_params);
    assert_eq!(
        descriptor.state_schema.as_ref().map(|s| s.as_str()),
        Some("example.effect.state@1")
    );
}

#[test]
fn incompatible_major_is_rejected_before_pointer_access() {
    let raw = OxiPluginDescriptorV1 {
        abi_major: ABI_MAJOR + 1,
        abi_minor: 0,
        struct_size: size_of::<OxiPluginDescriptorV1>() as u32,
        plugin_id: std::ptr::null(),
        plugin_version: std::ptr::null(),
        kind: 9,
        input_layout: 9,
        output_layout: 9,
        capabilities: 0,
        params: std::ptr::null(),
        param_count: 0,
        resources: std::ptr::null(),
        resource_count: 0,
        state_schema: std::ptr::null(),
        max_polyphony: 0,
    };
    let error = unsafe { descriptor_from_c(&raw) }.unwrap_err();
    assert_eq!(error.code, oxitone_core::error::codes::PLUGIN_ABI_MISMATCH);
}
