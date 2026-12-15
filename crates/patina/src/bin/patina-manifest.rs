//! Keep the OXP manifest and its generated TypeScript declarations tied to the ABI.
use oxitone_patina::Patina;
use oxitone_plugin::{manifest_json_from_meta, Plugin};

fn main() {
    println!(
        "{}",
        manifest_json_from_meta(&Patina::META).expect("valid Patina metadata")
    );
}
