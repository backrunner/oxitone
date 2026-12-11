//! Canonical portable project manifest (`oxitone.project.json`) writer matching
//! `oxitone::LoadedProject::open` and `@oxitone/core` `loadProject`.

use std::path::{Path, PathBuf};

use oxitone::PROJECT_FORMAT_VERSION;
use oxitone_core::canonical::to_canonical_json;
use oxitone_core::wire::{check_snapshot_version, ProjectSnapshot};
use oxitone_core::{codes, OxitoneError};
use serde_json::Value;

use super::fs_atomic::write_text_atomic;

/// Emit `oxitone.project.json` in `output_dir` using canonical Oxitone JSON encoding.
pub fn emit_portable_snapshot(
    snapshot: &ProjectSnapshot,
    output_dir: &Path,
) -> Result<PathBuf, OxitoneError> {
    check_snapshot_version(snapshot)?;
    let mut value = serde_json::to_value(snapshot).map_err(|err| {
        OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("failed to serialize snapshot: {err}"),
        )
    })?;
    let obj = value.as_object_mut().ok_or_else(|| {
        OxitoneError::new(
            codes::INVALID_PROJECT,
            "snapshot did not serialize as object",
        )
    })?;
    obj.insert(
        "formatVersion".to_string(),
        Value::String(PROJECT_FORMAT_VERSION.to_string()),
    );
    obj.insert("projectId".to_string(), Value::String(snapshot.id.clone()));

    let canonical = to_canonical_json(&value)?;
    let path = output_dir.join("oxitone.project.json");
    write_text_atomic(&path, &canonical)?;
    Ok(path)
}
