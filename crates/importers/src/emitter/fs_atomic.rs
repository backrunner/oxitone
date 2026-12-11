//! Atomic filesystem writes and safe destination directory preparation.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use oxitone_core::{codes, OxitoneError};

static NEXT_TMP: AtomicU64 = AtomicU64::new(0);

/// Validate and create `output_dir`. Refuses non-empty directories unless `force` is true.
pub fn prepare_output_dir(output_dir: &Path, force: bool) -> Result<(), OxitoneError> {
    if output_dir.as_os_str().is_empty() || output_dir.to_string_lossy().contains('\0') {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            "output directory must be a nonempty local path",
        ));
    }
    if output_dir.exists() {
        let meta = fs::symlink_metadata(output_dir).map_err(|err| {
            OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                format!("cannot access output directory: {err}"),
                output_dir.display().to_string(),
            )
        })?;
        if !meta.is_dir() {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                "output path exists and is not a directory",
                output_dir.display().to_string(),
            ));
        }
        if !force {
            let mut entries = fs::read_dir(output_dir).map_err(|err| {
                OxitoneError::with_path(
                    codes::ASSET_UNAVAILABLE,
                    format!("cannot read output directory: {err}"),
                    output_dir.display().to_string(),
                )
            })?;
            if entries.next().is_some() {
                return Err(OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    "output directory is not empty; pass --force to overwrite",
                    output_dir.display().to_string(),
                ));
            }
        }
    } else {
        fs::create_dir_all(output_dir).map_err(|err| {
            OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                format!("failed to create output directory: {err}"),
                output_dir.display().to_string(),
            )
        })?;
    }
    Ok(())
}

/// Write UTF-8 text atomically using temp file + fsync + rename.
pub fn write_text_atomic(path: &Path, content: &str) -> Result<(), OxitoneError> {
    write_bytes_atomic(path, content.as_bytes())
}

/// Write raw bytes atomically using temp file + fsync + rename.
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), OxitoneError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|err| {
        OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!("failed to create parent directory: {err}"),
            parent.display().to_string(),
        )
    })?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output");
    let seq = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(
        ".{file_name}.oxitone-import-{}-{seq}.tmp",
        std::process::id()
    ));

    let write_res = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)?;
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
        Ok(())
    })();

    write_res.map_err(|err| {
        let _ = fs::remove_file(&tmp);
        OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!("failed to write file: {err}"),
            path.display().to_string(),
        )
    })
}
