//! Native Rust `oxitone oxp` command execution backed by `oxitone-oxp`.

use std::collections::BTreeSet;
use std::fs;
use std::process::ExitCode;

use super::oxp_discovery::{compatible, discover_plugins, for_typegen};
use oxitone_core::{codes, OxitoneError};
use oxitone_oxp::{convert_oxp, generate_plugin_dts, inspect_oxp, PluginOrigin};
use serde_json::json;

pub use super::oxp_args::{parse_args, OxpSubcommand};
use crate::delegate;

pub fn run(sub: OxpSubcommand) -> Result<ExitCode, OxitoneError> {
    match sub {
        OxpSubcommand::Inspect { path } => {
            let info = inspect_oxp(&path)?;
            print_json(&info)?;
            Ok(ExitCode::SUCCESS)
        }
        OxpSubcommand::Verify {
            path,
            expected_sha256,
        } => {
            let info = inspect_oxp(&path)?;
            if let Some(expected) = expected_sha256 {
                if !info.oxp_sha256.eq_ignore_ascii_case(&expected) {
                    return Err(OxitoneError::new(
                        codes::PLUGIN_MANIFEST_MISMATCH,
                        format!(
                            "OXP SHA-256 mismatch: expected {expected}, actual {}",
                            info.oxp_sha256
                        ),
                    ));
                }
            }
            print_json(&json!({
                "ok": true,
                "pluginId": info.manifest.plugin.manifest.plugin_id,
                "pluginVersion": info.manifest.plugin.manifest.plugin_version,
                "format": info.format,
                "oxpSha256": info.oxp_sha256,
                "targets": info.targets,
            }))?;
            Ok(ExitCode::SUCCESS)
        }
        OxpSubcommand::Convert {
            input,
            output,
            format,
        } => {
            let res = convert_oxp(&input, &output, format)?;
            print_json(&json!({
                "outputPath": res.output_path.display().to_string(),
                "format": res.format,
                "oxpSha256": res.oxp_sha256,
                "entryCount": res.entry_count,
                "manifest": res.manifest,
            }))?;
            Ok(ExitCode::SUCCESS)
        }
        OxpSubcommand::List {
            project_root,
            global_only,
        } => {
            let (items, _) = discover_plugins(&project_root, global_only)?;
            let summary: Vec<_> = items
                .into_iter()
                .map(|item| {
                    let mut targets: Vec<String> = item.manifest.targets.keys().cloned().collect();
                    targets.sort();
                    let pm = &item.manifest.plugin.manifest;
                    let upper = pm
                        .max_host_version_exclusive
                        .as_ref()
                        .map(|v| format!(" <{v}"))
                        .unwrap_or_default();
                    json!({
                        "hostRange": format!(">={}{upper}", pm.min_host_version),
                        "compatible": compatible(&item),
                        "pluginId": item.manifest.plugin.manifest.plugin_id,
                        "pluginVersion": item.manifest.plugin.manifest.plugin_version,
                        "displayName": item.manifest.plugin.display_name,
                        "vendor": item.manifest.plugin.vendor,
                        "kind": item.manifest.plugin.manifest.kind,
                        "origin": match item.origin {
                            PluginOrigin::Project => "project",
                            PluginOrigin::Global => "global",
                        },
                        "format": item.format,
                        "targets": targets,
                        "path": item.path.display().to_string(),
                    })
                })
                .collect();
            print_json(&json!({ "plugins": summary }))?;
            Ok(ExitCode::SUCCESS)
        }
        OxpSubcommand::Typegen {
            project_root,
            out_path,
        } => {
            let discovered = for_typegen(&project_root)?;
            let mut unique_ids = BTreeSet::new();
            let mut combined = String::new();
            for item in &discovered {
                let pm = &item.manifest.plugin.manifest;
                if unique_ids.insert(pm.plugin_id.clone()) {
                    combined.push_str(&generate_plugin_dts(pm, &item.manifest.plugin.display_name));
                    combined.push('\n');
                }
            }
            let out_file = out_path.unwrap_or_else(|| project_root.join(".oxitone/plugins.d.ts"));
            if let Some(parent) = out_file.parent() {
                fs::create_dir_all(parent).map_err(|err| {
                    OxitoneError::with_path(
                        codes::ASSET_UNAVAILABLE,
                        format!("failed to create typegen directory: {err}"),
                        parent.display().to_string(),
                    )
                })?;
            }
            fs::write(&out_file, combined).map_err(|err| {
                OxitoneError::with_path(
                    codes::ASSET_UNAVAILABLE,
                    format!("failed to write typegen output: {err}"),
                    out_file.display().to_string(),
                )
            })?;
            print_json(&json!({
                "output": out_file.display().to_string(),
                "pluginCount": unique_ids.len(),
            }))?;
            Ok(ExitCode::SUCCESS)
        }
        OxpSubcommand::Delegate(forwarded) => delegate::run_ts_cli(&forwarded),
    }
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<(), OxitoneError> {
    let text = serde_json::to_string_pretty(value).map_err(|err| {
        OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("failed to serialize JSON output: {err}"),
        )
    })?;
    println!("{text}");
    Ok(())
}
