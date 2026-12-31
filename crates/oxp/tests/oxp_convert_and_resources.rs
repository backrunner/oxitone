//! Tests lossless `convert_oxp` (solid <-> bundle), entry listing, preset reading, and resources.

use std::path::PathBuf;

use oxitone_core::wire::{OxpPackageFormat, OxpPluginSpec, PluginManifest};
use oxitone_oxp::{
    bundle_to_solid, convert_oxp, inspect_oxp, solid_to_bundle, OxpBuilder, OxpPackFormat,
    OxpPackage, SolidWriteOptions,
};

fn test_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp/oxp-convert-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_spec() -> OxpPluginSpec {
    OxpPluginSpec {
        manifest: PluginManifest {
            plugin_id: "acme.convert.fx".into(),
            plugin_version: "1.2.3".into(),
            abi_major: 1,
            abi_minor: 0,
            min_host_version: "0.1.0".into(),
            max_host_version_exclusive: None,
            kind: "effect".into(),
            input_layout: "stereo".into(),
            output_layout: "stereo".into(),
            parameters: vec![],
            sidechain_input: false,
            reports_tail: false,
            supports_state: None,
            supports_resources: None,
            config_migrate: None,
            dynamic_resources: None,
            audio_passthrough: None,
            audio_tap: None,
            ui_only_params: None,
            transport_aware: None,
            midi_input: None,
            midi_output: None,
            prefer_isolation: None,
            initial_params_in_create: None,
            state_schema: None,
            resources: None,
            max_polyphony: None,
        },
        display_name: "ACME Convert FX".into(),
        vendor: "ACME".into(),
        license: Some("MIT".into()),
        description: Some("Test effect".into()),
        category: Some("effect".into()),
    }
}

#[test]
fn solid_bundle_conversion_is_lossless_and_reads_presets_and_resources() {
    let dir = test_dir("lossless");
    let solid_path = dir.join("acme.convert.fx.solid.oxp");
    let bundle_path = dir.join("acme.convert.fx.bundle.oxp");
    let roundtrip_path = dir.join("acme.convert.fx.roundtrip.oxp");

    let binary_bytes = vec![0x7f, b'E', b'L', b'F', 1, 2, 3, 4, 5, 6, 7, 8];
    let preset_json = br#"{"parameters":{"mix":0.75}}"#.to_vec();
    let resource_bytes = vec![0xde, 0xad, 0xbe, 0xef, 42, 99];
    let ui_json = br#"{"uiVersion":"1.0","pluginId":"acme.convert.fx"}"#.to_vec();

    OxpBuilder::new(sample_spec())
        .add_target_bytes(
            "darwin-arm64",
            Some("libacme_convert_fx.dylib".into()),
            binary_bytes.clone(),
            None,
            None,
        )
        .with_declarative_ui_bytes(ui_json.clone())
        .add_preset("warm", "Warm Mix", preset_json.clone())
        .add_resource("resources/table.bin", resource_bytes.clone())
        .write(
            &solid_path,
            OxpPackFormat::Solid(SolidWriteOptions::default()),
        )
        .unwrap();

    // Solid -> Bundle
    let to_bundle = solid_to_bundle(&solid_path, &bundle_path).unwrap();
    assert_eq!(to_bundle.format, OxpPackageFormat::Bundle);
    let bundle_pkg = OxpPackage::open(&bundle_path).unwrap();
    bundle_pkg.verify().unwrap();
    assert_eq!(bundle_pkg.list_presets().len(), 1);
    assert_eq!(bundle_pkg.list_presets()[0].id, "warm");
    let preset = bundle_pkg.read_preset("warm").unwrap().unwrap();
    assert_eq!(preset["parameters"]["mix"], 0.75);
    assert_eq!(
        bundle_pkg.read_resource("resources/table.bin").unwrap(),
        resource_bytes
    );
    assert!(bundle_pkg
        .list_entries()
        .contains(&"resources/table.bin".to_string()));

    // Bundle -> Solid
    let back_to_solid = bundle_to_solid(&bundle_path, &roundtrip_path).unwrap();
    assert_eq!(back_to_solid.format, OxpPackageFormat::Solid);
    let orig_info = inspect_oxp(&solid_path).unwrap();
    let rt_info = inspect_oxp(&roundtrip_path).unwrap();
    assert_eq!(orig_info.oxp_sha256, rt_info.oxp_sha256);
    assert_eq!(orig_info.entry_count, rt_info.entry_count);

    // Same-path convert must fail cleanly.
    assert!(convert_oxp(&solid_path, &solid_path, OxpPackFormat::Bundle).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}
