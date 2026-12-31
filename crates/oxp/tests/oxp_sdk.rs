use oxitone_core::wire::{OxpPackageFormat, OxpPluginSpec, PluginManifest};
use oxitone_oxp::{
    current_target_id, discover_in_dir, inspect_oxp, resolve_plugin, validate_entry_path,
    Compression, OxpBuilder, OxpPackFormat, OxpPackage, PluginOrigin, PluginScope, SolidArchive,
    SolidWriteOptions,
};

fn sample_plugin(id: &str, version: &str) -> OxpPluginSpec {
    OxpPluginSpec {
        display_name: format!("Test {id}"),
        vendor: "Oxitone Test".into(),
        license: Some("MPL-2.0".into()),
        description: Some("Test OXP plugin".into()),
        category: Some("effect".into()),
        manifest: PluginManifest {
            plugin_id: id.into(),
            plugin_version: version.into(),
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
    }
}

#[test]
fn solid_oxp1_deflate_and_store_4k_roundtrip_and_tamper_detection() {
    let dir = tempfile::tempdir().unwrap();
    let payload = vec![0xABu8; 12_345];
    let target = current_target_id();

    for (name, opts) in [
        (
            "deflate.oxp",
            SolidWriteOptions {
                compression: Compression::DeflateRaw,
                align_4k: false,
            },
        ),
        (
            "store4k.oxp",
            SolidWriteOptions {
                compression: Compression::Store,
                align_4k: true,
            },
        ),
    ] {
        let out = dir.path().join(name);
        let packed = OxpBuilder::new(sample_plugin("test.fx", "1.2.3"))
            .add_target_bytes(target, None, payload.clone(), None, None)
            .with_declarative_ui_value(&serde_json::json!({ "title": "Test FX", "groups": [] }))
            .unwrap()
            .add_preset("init", "Init", br#"{"parameters":{}}"#.to_vec())
            .write(&out, OxpPackFormat::Solid(opts))
            .unwrap();

        assert_eq!(packed.format, OxpPackageFormat::Solid);
        let fast = SolidArchive::read_manifest_fast(&out).unwrap();
        assert_eq!(fast.plugin.manifest.plugin_id, "test.fx");

        let insp = inspect_oxp(&out).unwrap();
        assert_eq!(insp.oxp_sha256, packed.oxp_sha256);
        assert!(insp.has_declarative_ui);
        assert!(insp.has_types);
        assert_eq!(insp.preset_count, 1);

        let pkg = OxpPackage::open(&out).unwrap();
        assert_eq!(
            pkg.read_declarative_ui().unwrap().unwrap()["title"],
            serde_json::json!("Test FX")
        );
        assert!(pkg.read_types().unwrap().unwrap().contains("test.fx"));
        assert!(pkg.read_preset("init").unwrap().is_some());

        if opts.compression == Compression::Store && opts.align_4k {
            let solid = SolidArchive::open(&out).unwrap();
            for entry in solid.entries().iter().skip(1) {
                assert_eq!(entry.data_offset % 4096, 0, "expected 4KB alignment");
            }
        }

        let cache = dir.path().join("cache");
        let mat = pkg.materialize_target(None, Some(&cache)).unwrap();
        assert_eq!(std::fs::read(&mat.library_path).unwrap(), payload);
        // Second call hits the verified cache.
        let mat2 = pkg.materialize_target(None, Some(&cache)).unwrap();
        assert_eq!(mat2.library_path, mat.library_path);

        // Corrupt a single payload byte and verify rejection.
        let mut corrupted = std::fs::read(&out).unwrap();
        let mid = corrupted.len() / 2;
        corrupted[mid] ^= 0xFF;
        let bad_path = dir.path().join(format!("bad-{name}"));
        std::fs::write(&bad_path, corrupted).unwrap();
        assert!(inspect_oxp(&bad_path).is_err());
    }
}

#[test]
fn bundle_format_is_isomorphic_and_zero_copy() {
    let dir = tempfile::tempdir().unwrap();
    let payload = vec![0x55u8; 4096];
    let target = current_target_id();
    let out = dir.path().join("test.bundle.oxp");

    let packed = OxpBuilder::new(sample_plugin("test.bundle", "2.0.0"))
        .add_target_bytes(target, None, payload.clone(), None, None)
        .write(&out, OxpPackFormat::Bundle)
        .unwrap();

    assert_eq!(packed.format, OxpPackageFormat::Bundle);
    assert!(out.is_dir());
    let insp = inspect_oxp(&out).unwrap();
    assert_eq!(insp.format, OxpPackageFormat::Bundle);
    assert_eq!(insp.oxp_sha256, packed.oxp_sha256);

    let pkg = OxpPackage::open(&out).unwrap();
    let mat = pkg.materialize_target(None, None).unwrap();
    assert!(mat
        .library_path
        .starts_with(std::fs::canonicalize(&out).unwrap()));
    assert_eq!(std::fs::read(&mat.library_path).unwrap(), payload);
}

#[test]
fn resolver_prefers_project_over_global_and_honors_scopes() {
    let dir = tempfile::tempdir().unwrap();
    let project_dir = dir.path().join("project/plugins");
    let global_dir = dir.path().join("global");
    let target = current_target_id();

    OxpBuilder::new(sample_plugin("vendor.synth", "1.0.0"))
        .add_target_bytes(target, None, vec![1, 2, 3], None, None)
        .write(
            &project_dir.join("vendor.synth.oxp"),
            OxpPackFormat::Solid(SolidWriteOptions::default()),
        )
        .unwrap();
    OxpBuilder::new(sample_plugin("vendor.synth", "2.0.0"))
        .add_target_bytes(target, None, vec![4, 5, 6], None, None)
        .write(&global_dir.join("vendor.synth.oxp"), OxpPackFormat::Bundle)
        .unwrap();
    OxpBuilder::new(sample_plugin("vendor.global_only", "1.5.0"))
        .add_target_bytes(target, None, vec![7, 8, 9], None, None)
        .write(
            &global_dir.join("vendor.global_only.oxp"),
            OxpPackFormat::Solid(SolidWriteOptions::default()),
        )
        .unwrap();

    assert_eq!(
        discover_in_dir(&project_dir, PluginOrigin::Project).len(),
        1
    );
    assert_eq!(discover_in_dir(&global_dir, PluginOrigin::Global).len(), 2);

    // Auto: project shadows global even when global has a newer version (Node.js model).
    let auto = resolve_plugin(
        "vendor.synth",
        None,
        PluginScope::Auto,
        std::slice::from_ref(&project_dir),
        std::slice::from_ref(&global_dir),
    )
    .unwrap();
    assert_eq!(auto.origin, PluginOrigin::Project);
    assert_eq!(auto.manifest.plugin.manifest.plugin_version, "1.0.0");

    // Global scope selects the global 2.0.0 bundle.
    let global = resolve_plugin(
        "vendor.synth",
        Some("^2.0"),
        PluginScope::Global,
        std::slice::from_ref(&project_dir),
        std::slice::from_ref(&global_dir),
    )
    .unwrap();
    assert_eq!(global.origin, PluginOrigin::Global);
    assert_eq!(global.manifest.plugin.manifest.plugin_version, "2.0.0");

    // Project scope rejects global-only plugin.
    assert!(resolve_plugin(
        "vendor.global_only",
        None,
        PluginScope::Project,
        std::slice::from_ref(&project_dir),
        std::slice::from_ref(&global_dir),
    )
    .is_err());

    // Unsafe paths are rejected.
    assert!(validate_entry_path("../escape").is_err());
    assert!(validate_entry_path("/abs/path").is_err());
    assert!(validate_entry_path("back\\slash").is_err());
    assert!(validate_entry_path("C:drive").is_err());
    assert!(validate_entry_path("file:stream").is_err());
}

#[test]
fn security_rejects_deflate_bomb_path_traversal_id_and_bundle_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let target = current_target_id();

    // 1. Path-traversal pluginId is rejected at build time.
    let bad_id_out = dir.path().join("bad_id.oxp");
    assert!(OxpBuilder::new(sample_plugin("../evil", "1.0.0"))
        .add_target_bytes(target, None, vec![1, 2, 3], None, None)
        .write(
            &bad_id_out,
            OxpPackFormat::Solid(SolidWriteOptions::default())
        )
        .is_err());

    // 2. Deflate bomb: valid OXP1 archive whose TOC lies about uncompressed_size (16 bytes)
    // while the raw deflate stream actually expands to 128 KiB -> must be rejected cleanly.
    let bomb_out = dir.path().join("bomb.oxp");
    let big_zeroes = vec![0u8; 128 * 1024];
    OxpBuilder::new(sample_plugin("test.bomb", "1.0.0"))
        .add_target_bytes(target, None, big_zeroes, None, None)
        .write(
            &bomb_out,
            OxpPackFormat::Solid(SolidWriteOptions {
                compression: Compression::DeflateRaw,
                align_4k: false,
            }),
        )
        .unwrap();
    let mut bytes = std::fs::read(&bomb_out).unwrap();
    let toc_offset = u64::from_le_bytes(bytes[32..40].try_into().unwrap()) as usize;
    let footer_offset = bytes.len() - 44;
    // Entry 0 is oxp.json (fixed 64 + 8 bytes path = 72 bytes); entry 1 starts at toc_offset + 72.
    let entry1 = toc_offset + 64 + "oxp.json".len();
    // Overwrite entry 1 uncompressed_size (bytes 24..32) to 16 bytes, then recompute TOC CRC32 + archive SHA-256.
    bytes[entry1 + 24..entry1 + 32].copy_from_slice(&16u64.to_le_bytes());
    let toc_crc = crc32fast::hash(&bytes[toc_offset..footer_offset]);
    bytes[footer_offset + 32..footer_offset + 36].copy_from_slice(&toc_crc.to_le_bytes());
    let archive_sha = oxitone_oxp::sha256_bytes(&bytes[..footer_offset]);
    bytes[footer_offset..footer_offset + 32].copy_from_slice(&archive_sha);
    let bomb_tampered = dir.path().join("bomb_tampered.oxp");
    std::fs::write(&bomb_tampered, &bytes).unwrap();
    assert!(
        inspect_oxp(&bomb_tampered).is_err(),
        "deflate bomb exceeding declared uncompressed_size must be rejected"
    );

    // 3. Bundle symlink rejection & live on-disk tamper detection after open().
    let bundle_dir = dir.path().join("test.sym.oxp");
    OxpBuilder::new(sample_plugin("test.sym", "1.0.0"))
        .add_target_bytes(target, None, vec![9, 8, 7, 6], None, None)
        .write(&bundle_dir, OxpPackFormat::Bundle)
        .unwrap();
    let pkg = OxpPackage::open(&bundle_dir).unwrap();
    pkg.verify().unwrap();
    // Mutate a file on disk after open() -> verify() must re-hash live disk and fail.
    std::fs::write(bundle_dir.join("extra.txt"), b"tampered").unwrap();
    assert!(pkg.verify().is_err());
    std::fs::remove_file(bundle_dir.join("extra.txt")).unwrap();

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(bundle_dir.join("oxp.json"), bundle_dir.join("link.json"))
            .unwrap();
        assert!(
            OxpPackage::open(&bundle_dir).is_err(),
            "bundle containing any symlink must be rejected"
        );
    }
}
