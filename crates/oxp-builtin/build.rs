//! Compile the independent distribution version into the ABI and manifest together.
use std::{env, fs, path::PathBuf};

fn main() {
    let file = "../../registry/official.json";
    println!("cargo:rerun-if-changed={file}");
    let data: serde_json::Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert_eq!(data["formatVersion"], 1, "unsupported OXP release plan");
    let versions = data["versions"].as_object().expect("official OXP versions");
    let mut table =
        String::from("pub fn standalone_version(id: &str) -> Option<&'static str> { match id {\n");
    for (id, value) in versions {
        let version = value.as_str().expect("OXP version");
        let v = semver::Version::parse(version).expect("invalid OXP version");
        assert!(
            v.build.is_empty(),
            "npm package versions must not contain build metadata"
        );
        table.push_str(&format!("{id:?} => Some({version:?}),\n"));
    }
    table.push_str("_ => None, } }");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("versions.rs"), table).unwrap();
    let selected = match env::var("CARGO_PKG_NAME").unwrap().as_str() {
        "oxitone-oxp-builtin" => {
            println!("cargo:rerun-if-env-changed=OXITONE_OXP_PLUGIN_ID");
            env::var("OXITONE_OXP_PLUGIN_ID").unwrap_or_else(|_| "oxitone.eq".to_string())
        }
        "oxitone-patina" => "oxitone.patina".into(),
        "oxitone-bitwave" => "oxitone.bitwave".into(),
        _ => unreachable!(),
    };
    let version = versions[&selected].as_str().unwrap();
    fs::write(out.join("version.rs"), format!("c{version:?}")).unwrap();
    println!("cargo:rustc-env=OXITONE_SELECTED_PLUGIN_ID={selected}");
    println!("cargo:rustc-env=OXITONE_STANDALONE_VERSION={version}");
}
