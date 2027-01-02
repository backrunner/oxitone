//! Project declarations cover every declared version of a plugin, without a JavaScript runtime.

use std::fs;
use std::path::Path;
use std::process::Command;

use oxitone_core::wire::OxpPluginSpec;
use oxitone_oxp::{current_target_id, OxpBuilder, OxpPackFormat, SolidWriteOptions};
use serde_json::json;

fn package(root: &Path, version: &str, parameter: &str) -> String {
    let spec: OxpPluginSpec = serde_json::from_value(json!({
        "displayName": "Pad", "vendor": "Acme", "pluginId": "acme.pad", "pluginVersion": version,
        "abiMajor": 1, "abiMinor": 0, "minHostVersion": "0.1.0", "kind": "effect",
        "inputLayout": "stereo", "outputLayout": "stereo",
        "sidechainInput": false, "reportsTail": false,
        "parameters": [{
            "id": parameter, "label": parameter, "unit": "normalized",
            "min": 0, "max": 1, "default": 0, "smoothing": "none",
            "rate": "audio", "automation": true, "mapping": "linear",
        }],
    }))
    .unwrap();
    OxpBuilder::new(spec)
        .add_target_bytes(
            current_target_id(),
            None,
            version.as_bytes().to_vec(),
            None,
            None,
        )
        .write(
            &root.join(format!("plugins/{version}.oxp")),
            OxpPackFormat::Solid(SolidWriteOptions::default()),
        )
        .unwrap()
        .oxp_sha256
}

fn typegen(root: &Path, dependencies: serde_json::Value) -> Result<String, String> {
    let config = json!({
        "formatVersion": 1, "entry": "song.ts",
        "plugins": { "resolveGlobal": false, "dependencies": { "acme.pad": dependencies } },
    });
    fs::write(root.join("oxitone.json"), config.to_string()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_oxitone"))
        .args(["oxp", "typegen", "--project"])
        .arg(root)
        .output()
        .unwrap();
    if result.status.success() {
        Ok(fs::read_to_string(root.join(".oxitone/plugins.d.ts")).unwrap())
    } else {
        Err(String::from_utf8(result.stderr).unwrap())
    }
}

#[test]
fn declares_each_version_with_its_own_parameters() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("plugins")).unwrap();
    let first = package(root, "1.0.0", "tone");
    let second = package(root, "2.0.0", "colour");

    let lock = |version: &str, sha256: &str| json!({ "version": version, "sha256": sha256 });
    let types = typegen(
        root,
        json!([lock("^2.0.0", &second), lock("^1.0.0", &first)]),
    )
    .unwrap();
    assert!(types.contains("\"acme.pad@1.0.0\": OxitonePluginTypes[\"acme.pad\"];"));
    let (plain, versioned) = types.split_once("\"acme.pad@2.0.0\": {").unwrap();
    assert!(plain.contains("\"tone\"?: number;") && !plain.contains("\"colour\""));
    assert!(versioned.contains("\"colour\"?: number;"));

    // One dependency is still written as an object.
    assert_eq!(typegen(root, lock("^1.0.0", &first)).unwrap(), types);

    let missing = typegen(
        root,
        json!([lock("^1.0.0", &first), lock("^3.0.0", &second)]),
    );
    assert!(missing.unwrap_err().contains("acme.pad ^3.0.0"));
}
