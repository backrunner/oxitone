//! Print JSON descriptors and ABI 1.0 manifests for all first-party Oxitone plugins.

use oxitone_core::wire::PluginManifest;
use oxitone_oxp_builtin::{all_builtin_plugin_ids, builtin_manifest};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BuiltinPluginMeta {
    plugin_id: String,
    display_name: String,
    category: &'static str,
    manifest: PluginManifest,
}

fn title_case_slug(plugin_id: &str) -> String {
    let slug = plugin_id.strip_prefix("oxitone.").unwrap_or(plugin_id);
    let words: Vec<String> = slug
        .split(['-', '_', '.'])
        .filter(|w| !w.is_empty())
        .map(|w| match w {
            "eq" | "lfo" | "mid" | "ms" | "dc" | "dsp" => w.to_ascii_uppercase(),
            "lufs" => "LUFS".to_owned(),
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            }
        })
        .collect();
    format!("Oxitone {}", words.join(" "))
}

fn main() {
    let mut entries = Vec::new();
    for plugin_id in all_builtin_plugin_ids() {
        let manifest = builtin_manifest(&plugin_id)
            .unwrap_or_else(|| panic!("missing built-in manifest for {plugin_id}"));
        let category = if manifest.audio_passthrough == Some(true) {
            "visualizer"
        } else if manifest.kind == "instrument" {
            "instrument"
        } else {
            "effect"
        };
        entries.push(BuiltinPluginMeta {
            display_name: title_case_slug(&plugin_id),
            category,
            plugin_id,
            manifest,
        });
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&entries).expect("serialize builtin plugin metadata")
    );
}
