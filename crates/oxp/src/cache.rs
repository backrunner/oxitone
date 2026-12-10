//! Content-addressed read-only extraction cache for solid `.oxp` target binaries.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use oxitone_core::wire::{OxpPackageFormat, OxpTargetArtifact};
use oxitone_core::{codes, OxitoneError};

use crate::format::{oxp_err, sha256_hex};
use crate::package::MaterializedTarget;
use crate::solid::SolidArchive;

static CACHE_NONCE: AtomicU64 = AtomicU64::new(1);

fn io_err(e: std::io::Error) -> OxitoneError {
    OxitoneError::new(codes::ASSET_UNAVAILABLE, e.to_string())
}

/// Default content-addressed extraction cache directory for solid `.oxp` binaries.
pub fn default_cache_dir() -> PathBuf {
    if let Ok(explicit) = std::env::var("OXITONE_OXP_CACHE_DIR") {
        if !explicit.trim().is_empty() {
            return PathBuf::from(explicit);
        }
    }
    #[cfg(target_os = "windows")]
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.trim().is_empty() {
            return PathBuf::from(local)
                .join("Oxitone")
                .join("Cache")
                .join("oxp-extracted");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("oxitone").join("oxp-extracted");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home)
                .join(".cache")
                .join("oxitone")
                .join("oxp-extracted");
        }
    }
    std::env::temp_dir().join(format!("oxitone-oxp-extracted-{}", std::process::id()))
}

fn verify_cached_file(path: &Path, expected_sha256: &str) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = meta.permissions().mode();
        if mode & 0o111 == 0 || mode & 0o002 != 0 {
            return false;
        }
    }
    fs::read(path)
        .map(|bytes| sha256_hex(&bytes).eq_ignore_ascii_case(expected_sha256))
        .unwrap_or(false)
}

pub(crate) fn extract_solid_target(
    solid: &SolidArchive,
    oxp_sha256: String,
    target_id: &str,
    artifact: &OxpTargetArtifact,
    cache_dir: Option<&Path>,
) -> Result<MaterializedTarget, OxitoneError> {
    let cache_root = cache_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(default_cache_dir);
    let filename = Path::new(&artifact.entry)
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| oxp_err("OXP target entry has no filename"))?;
    let artifact_sha = artifact.sha256.to_ascii_lowercase();
    let target_dir = cache_root.join(&artifact_sha).join(target_id);
    let cached_path = target_dir.join(filename);
    if verify_cached_file(&cached_path, &artifact.sha256) {
        return Ok(MaterializedTarget {
            target: target_id.to_owned(),
            library_path: cached_path,
            oxp_sha256,
            binary_sha256: artifact.sha256.to_ascii_lowercase(),
            format: OxpPackageFormat::Solid,
        });
    }
    if fs::symlink_metadata(&cached_path).is_ok() {
        let _ = remove_readonly(&cached_path);
    }
    let bytes = solid.read_entry(&artifact.entry)?;
    let actual = sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(&artifact.sha256) {
        return Err(oxp_err("OXP solid target binary SHA-256 mismatch"));
    }
    fs::create_dir_all(&target_dir).map_err(io_err)?;
    let nonce = CACHE_NONCE.fetch_add(1, Ordering::Relaxed);
    let tmp = target_dir.join(format!("{filename}.tmp.{}.{nonce}", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&tmp)?.permissions();
            perms.set_mode(0o555);
            fs::set_permissions(&tmp, perms)?;
        }
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = remove_readonly(&tmp);
        return Err(io_err(err));
    }
    if let Err(rename_err) = fs::rename(&tmp, &cached_path) {
        let _ = remove_readonly(&tmp);
        if !verify_cached_file(&cached_path, &actual) {
            return Err(io_err(rename_err));
        }
    }
    Ok(MaterializedTarget {
        target: target_id.to_owned(),
        library_path: cached_path,
        oxp_sha256,
        binary_sha256: actual,
        format: OxpPackageFormat::Solid,
    })
}

fn remove_readonly(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::symlink_metadata(path) {
            if !meta.file_type().is_symlink() {
                let mut perms = meta.permissions();
                perms.set_mode(0o644);
                let _ = fs::set_permissions(path, perms);
            }
        }
    }
    fs::remove_file(path)
}
