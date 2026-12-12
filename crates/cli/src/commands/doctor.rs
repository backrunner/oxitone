//! Native Rust `oxitone doctor` command with component drift and project compatibility checks.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use oxitone::{list_output_devices, Engine, PROTOCOL_VERSION};
use oxitone_core::{codes, OxitoneError};
use serde_json::{json, Value};

use crate::commands::doctor_project::inspect_project;
use crate::delegate;

pub fn run(explicit_project: Option<&Path>) -> Result<ExitCode, OxitoneError> {
    let _engine = Engine::new(None)?;
    let devices = list_output_devices()?;
    let cli_version = env!("CARGO_PKG_VERSION");
    let exe_path = std::env::current_exe()
        .ok()
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p));
    let (channel, upgrade_cmd) = detect_channel(exe_path.as_deref());

    let mut issues: Vec<Value> = Vec::new();
    let ts_status = probe_ts_service(cli_version, &upgrade_cmd, &mut issues);
    let preview_status =
        probe_preview_app(exe_path.as_deref(), cli_version, &upgrade_cmd, &mut issues);
    let vst3_status = probe_vst3_host(exe_path.as_deref());

    let project_target = explicit_project.map(Path::to_path_buf).or_else(|| {
        let cwd = std::env::current_dir().ok()?;
        if cwd.join("oxitone.json").is_file() || cwd.join("oxitone.project.json").is_file() {
            Some(cwd)
        } else {
            None
        }
    });

    let mut project_failed = false;
    let project_value = project_target.map(|target| {
        let (report, ok) = inspect_project(&target, &mut issues);
        if explicit_project.is_some() && !ok {
            project_failed = true;
        }
        report
    });

    let wire_devices: Vec<Value> = devices
        .iter()
        .map(|device| {
            json!({
                "id": device.id,
                "name": device.name,
                "nominalSampleRates": device.nominal_sample_rates,
                "bufferFrameSizeRange": [
                    device.buffer_frame_size_range.0,
                    device.buffer_frame_size_range.1,
                ],
                "isDefault": device.is_default,
            })
        })
        .collect();

    let mut output = json!({
        "version": cli_version,
        "protocolVersion": PROTOCOL_VERSION,
        "channel": channel,
        "upgradeCommand": upgrade_cmd,
        "components": {
            "cli": {
                "available": true,
                "version": cli_version,
                "path": exe_path.as_ref().map(|p| p.display().to_string()),
            },
            "tsDocumentService": ts_status,
            "previewApp": preview_status,
            "vst3Host": vst3_status,
        },
        "issues": issues,
        "devices": wire_devices,
    });
    if let Some(proj) = project_value {
        output["project"] = proj;
    }

    let text = serde_json::to_string_pretty(&output).map_err(|err| {
        OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("failed to serialize doctor output: {err}"),
        )
    })?;
    println!("{text}");
    Ok(if project_failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn detect_channel(exe_path: Option<&Path>) -> (&'static str, &'static str) {
    if let Ok(forced) = std::env::var("OXITONE_INSTALL_CHANNEL") {
        match forced.trim() {
            "homebrew" => return ("homebrew", "brew upgrade backrunner/tap/oxitone"),
            "standalone" => return ("standalone", "oxitone upgrade"),
            "npm" => return ("npm", "npm install -g @oxitone/cli@latest"),
            "checkout" => return ("checkout", "git pull && pnpm build && pnpm install:cli"),
            _ => {}
        }
    }
    if let Some(exe) = exe_path {
        for ancestor in exe.ancestors().skip(1).take(3) {
            let receipt = ancestor.join("install-receipt.json");
            if let Ok(text) = std::fs::read_to_string(&receipt) {
                if let Ok(val) = serde_json::from_str::<Value>(&text) {
                    match val.get("channel").and_then(Value::as_str) {
                        Some("homebrew") => {
                            return ("homebrew", "brew upgrade backrunner/tap/oxitone")
                        }
                        Some("standalone") => return ("standalone", "oxitone upgrade"),
                        Some("npm") => return ("npm", "npm install -g @oxitone/cli@latest"),
                        _ => {}
                    }
                }
            }
            if ancestor.join("Cargo.toml").is_file()
                && ancestor.join("pnpm-workspace.yaml").is_file()
            {
                return ("checkout", "git pull && pnpm build && pnpm install:cli");
            }
        }
        let s = exe.to_string_lossy();
        if s.contains("/Cellar/oxitone/") || s.contains("/homebrew/opt/oxitone/") {
            return ("homebrew", "brew upgrade backrunner/tap/oxitone");
        }
    }
    ("standalone", "oxitone upgrade")
}

fn probe_ts_service(cli_version: &str, upgrade_cmd: &str, issues: &mut Vec<Value>) -> Value {
    let Ok(entry) = delegate::locate_ts_cli_entry() else {
        return json!({ "available": false });
    };
    let pkg_json = entry
        .parent()
        .and_then(Path::parent)
        .map(|root| root.join("package.json"));
    let version = pkg_json
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("version").and_then(Value::as_str).map(String::from));
    if let Some(ref ts_ver) = version {
        if ts_ver != cli_version {
            issues.push(json!({
                "severity": "warning",
                "component": "tsDocumentService",
                "message": format!("@oxitone/cli version ({ts_ver}) differs from native oxitone CLI ({cli_version})"),
                "remediation": upgrade_cmd,
            }));
        }
    }
    let runtime = delegate::resolve_js_runtime().ok().map(|(bin, _)| bin);
    json!({
        "available": true,
        "path": entry.display().to_string(),
        "version": version,
        "runtime": runtime,
    })
}

fn probe_preview_app(
    exe_path: Option<&Path>,
    cli_version: &str,
    upgrade_cmd: &str,
    issues: &mut Vec<Value>,
) -> Value {
    let mut candidates = Vec::new();
    if let Ok(explicit) = std::env::var("OXITONE_PREVIEW_PATH") {
        if !explicit.trim().is_empty() {
            candidates.push(PathBuf::from(explicit));
        }
    }
    if let Some(exe) = exe_path {
        for ancestor in exe.ancestors().skip(1).take(4) {
            candidates.push(ancestor.join("Oxitone Preview.app"));
            candidates.push(ancestor.join("target/release/Oxitone Preview.app"));
            candidates.push(ancestor.join("target/debug/Oxitone Preview.app"));
        }
    }
    candidates.push(PathBuf::from("/Applications/Oxitone Preview.app"));
    for candidate in candidates {
        let bin = if candidate.extension().and_then(|s| s.to_str()) == Some("app") {
            candidate.join("Contents/MacOS/oxitone-preview")
        } else {
            candidate.clone()
        };
        if bin.is_file() {
            let plist = candidate.join("Contents/Info.plist");
            let version = std::fs::read_to_string(plist)
                .ok()
                .and_then(|text| extract_plist_short_version(&text));
            if let Some(ref app_ver) = version {
                if app_ver != cli_version {
                    issues.push(json!({
                        "severity": "warning",
                        "component": "previewApp",
                        "message": format!("Oxitone Preview.app version ({app_ver}) differs from CLI version ({cli_version})"),
                        "remediation": upgrade_cmd,
                    }));
                }
            }
            return json!({
                "available": true,
                "path": candidate.display().to_string(),
                "version": version,
            });
        }
    }
    json!({ "available": false })
}

fn extract_plist_short_version(plist: &str) -> Option<String> {
    let key = "<key>CFBundleShortVersionString</key>";
    let after = plist.split_once(key)?.1;
    let start = after.find("<string>")? + "<string>".len();
    let end = after[start..].find("</string>")? + start;
    Some(after[start..end].trim().to_string())
}

fn probe_vst3_host(exe_path: Option<&Path>) -> Value {
    let mut candidates = Vec::new();
    if let Ok(explicit) = std::env::var("OXITONE_VST3_HOST_PATH") {
        if !explicit.trim().is_empty() {
            candidates.push(PathBuf::from(explicit));
        }
    }
    if let Some(exe) = exe_path {
        for ancestor in exe.ancestors().skip(1).take(4) {
            candidates.push(ancestor.join("vst3/oxitone-vst3-host"));
            candidates.push(ancestor.join("target/release/oxitone-vst3-host"));
            candidates.push(ancestor.join("target/debug/oxitone-vst3-host"));
        }
    }
    for candidate in candidates {
        if candidate.is_file() {
            return json!({
                "available": true,
                "path": candidate.display().to_string(),
            });
        }
    }
    json!({ "available": false })
}
