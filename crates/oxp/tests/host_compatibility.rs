use oxitone_core::codes;
use oxitone_core::wire::OxpPluginSpec;
use oxitone_oxp::{current_target_id, resolve_plugin, OxpBuilder, OxpPackFormat, PluginScope};

#[test]
fn prefers_compatible_stable_releases_and_keeps_exact_pins() {
    let temp = tempfile::tempdir().unwrap();
    let dirs = [temp.path().to_owned()];
    let build = |version: &str, minimum: &str, upper: Option<&str>, target: &str| {
        let manifest: OxpPluginSpec = serde_json::from_value(serde_json::json!({
            "displayName":"Gain", "vendor":"Example", "pluginId":"demo.gain", "pluginVersion":version,
            "abiMajor":1, "abiMinor":0, "minHostVersion":minimum, "maxHostVersionExclusive":upper,
            "kind":"effect", "inputLayout":"stereo", "outputLayout":"stereo",
            "sidechainInput":false, "reportsTail":false, "parameters":[],
        })).unwrap();
        OxpBuilder::new(manifest)
            .add_target_bytes(target, None, vec![1, 2, 3], None, None)
            .write(
                &temp.path().join(format!("{version}.oxp")),
                OxpPackFormat::Bundle,
            )
    };
    let host = env!("CARGO_PKG_VERSION");
    let target = current_target_id();
    build("1.0.0", "0.1.0", None, target).unwrap();
    build("1.1.0", &format!("{host}+vendor"), None, target).unwrap();
    build("1.2.0", "0.1.0", Some(host), target).unwrap();
    build("1.3.0", "99.0.0", None, target).unwrap();
    build("1.4.0", "0.1.0", None, "wasm32-oxp").unwrap();
    build("1.5.0-alpha", "0.1.0", None, target).unwrap();
    assert!(build("1.6.0", host, Some(host), target).is_err());
    let find = |req| resolve_plugin("demo.gain", req, PluginScope::Project, &dirs, &[]);
    assert_eq!(
        find(None).unwrap().manifest.plugin.manifest.plugin_version,
        "1.1.0"
    );
    assert_eq!(
        find(Some(">= 1.0.0 <2.0.0"))
            .unwrap()
            .manifest
            .plugin
            .manifest
            .plugin_version,
        "1.1.0"
    );
    assert_eq!(
        find(Some("1.0.0"))
            .unwrap()
            .manifest
            .plugin
            .manifest
            .plugin_version,
        "1.0.0"
    );
    assert_eq!(
        find(Some("1.2.0")).unwrap_err().code,
        codes::PLUGIN_ABI_MISMATCH
    );
}
