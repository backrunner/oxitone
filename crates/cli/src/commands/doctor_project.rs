//! Portable and source project inspection for `oxitone doctor`.

use std::path::Path;

use oxitone::LoadedProject;
use oxitone_core::codes;
use serde_json::{json, Value};

pub fn inspect_project(target: &Path, issues: &mut Vec<Value>) -> (Value, bool) {
    if target.join("oxitone.project.json").is_file()
        || target.file_name().and_then(|s| s.to_str()) == Some("oxitone.project.json")
    {
        return match LoadedProject::open(target) {
            Ok(loaded) => (
                json!({
                    "ok": true,
                    "kind": "portable",
                    "path": loaded.asset_base_dir.display().to_string(),
                    "projectProtocolVersion": loaded.snapshot.protocol_version,
                }),
                true,
            ),
            Err(err) => {
                issues.push(json!({
                    "severity": "error",
                    "component": "project",
                    "code": err.code,
                    "message": err.message,
                }));
                (
                    json!({
                        "ok": false,
                        "kind": "portable",
                        "path": target.display().to_string(),
                    }),
                    false,
                )
            }
        };
    }

    let manifest_path = if target.is_dir() {
        target.join("oxitone.json")
    } else {
        target.to_path_buf()
    };
    let root = if target.is_dir() {
        target
    } else {
        target.parent().unwrap_or(Path::new("."))
    };
    let mut ok = true;
    let mut format_version = None;
    let mut required_oxitone = None;
    if manifest_path.is_file() {
        match std::fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        {
            Some(val) => {
                format_version = val.get("formatVersion").and_then(Value::as_u64);
                required_oxitone = val.get("oxitone").and_then(Value::as_str).map(String::from);
                if format_version != Some(1) {
                    ok = false;
                    issues.push(json!({
                        "severity": "error",
                        "component": "project",
                        "code": codes::PROTOCOL_VERSION_UNSUPPORTED,
                        "message": format!("unsupported oxitone.json formatVersion: {:?}", val.get("formatVersion")),
                        "remediation": "oxitone upgrade",
                    }));
                }
            }
            None => {
                ok = false;
                issues.push(json!({
                    "severity": "error",
                    "component": "project",
                    "code": codes::INVALID_PROJECT,
                    "message": format!("invalid JSON in {}", manifest_path.display()),
                }));
            }
        }
    }
    let journal_path = root.join(".oxitone-source-save/journal.json");
    if journal_path.is_file() {
        match std::fs::read_to_string(&journal_path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        {
            Some(val) if val.get("version").and_then(Value::as_u64) == Some(2) => {
                issues.push(json!({
                    "severity": "warning",
                    "component": "project",
                    "code": "SourceChanged",
                    "message": format!("pending source save journal at {}", journal_path.display()),
                }));
            }
            _ => {
                ok = false;
                issues.push(json!({
                    "severity": "error",
                    "component": "project",
                    "code": "SourceChanged",
                    "message": format!("unsupported or corrupt recovery journal preserved at {}", journal_path.display()),
                }));
            }
        }
    }
    (
        json!({
            "ok": ok,
            "kind": "source",
            "path": root.display().to_string(),
            "formatVersion": format_version,
            "requiredOxitone": required_oxitone,
        }),
        ok,
    )
}
