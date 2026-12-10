//! Unpacked directory bundle (`*.oxp/`) reader, verifier, and atomic writer.
//! Logically isomorphic to solid `OXP1` archives: identical relative POSIX paths
//! and `oxp.json` manifest; canonical bundle digest hashes sorted `<path>:<sha256>\n`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use oxitone_core::wire::OxpManifest;
use oxitone_core::{codes, OxitoneError};
use sha2::{Digest, Sha256};

use crate::format::{
    check_path_collisions, hex_encode, oxp_err, sha256_hex, validate_entry_path, validate_manifest,
    PackageEntry, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_MANIFEST_BYTES,
};
use crate::solid::verify_manifest_digests;

static STAGE_NONCE: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct BundleArchive {
    root: PathBuf,
    manifest: OxpManifest,
    entry_hashes: BTreeMap<String, String>,
    bundle_sha256: String,
}

fn io_err(e: std::io::Error) -> OxitoneError {
    OxitoneError::new(codes::ASSET_UNAVAILABLE, e.to_string())
}

fn canonical_bundle_digest(entry_hashes: &BTreeMap<String, String>) -> String {
    let mut hasher = Sha256::new();
    for (rel, sha) in entry_hashes {
        hasher.update(rel.as_bytes());
        hasher.update(b":");
        hasher.update(sha.as_bytes());
        hasher.update(b"\n");
    }
    hex_encode(&hasher.finalize())
}

fn collect_files(
    root: &Path,
    canonical_root: &Path,
    rel_prefix: &str,
    out: &mut BTreeMap<String, String>,
) -> Result<(), OxitoneError> {
    let mut entries: Vec<_> = fs::read_dir(root)
        .map_err(io_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(io_err)?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            return Err(oxp_err("OXP bundle contains non-UTF-8 filename"));
        };
        if name_str == ".DS_Store" {
            continue;
        }
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(io_err)?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            return Err(oxp_err(format!(
                "OXP bundle symlinks are forbidden: {name_str:?}"
            )));
        }
        let rel = if rel_prefix.is_empty() {
            name_str.to_string()
        } else {
            format!("{rel_prefix}/{name_str}")
        };
        if ft.is_dir() {
            collect_files(&path, canonical_root, &rel, out)?;
        } else if ft.is_file() {
            validate_entry_path(&rel)?;
            if out.len() >= MAX_ENTRIES {
                return Err(oxp_err("OXP bundle exceeds max entry count"));
            }
            if meta.len() > MAX_ENTRY_BYTES as u64 {
                return Err(oxp_err(format!(
                    "OXP bundle entry exceeds size budget: {rel:?}"
                )));
            }
            let bytes = fs::read(&path).map_err(io_err)?;
            out.insert(rel, sha256_hex(&bytes));
        } else {
            return Err(oxp_err(format!(
                "OXP bundle contains unsupported special file: {rel:?}"
            )));
        }
    }
    let _ = canonical_root;
    Ok(())
}

impl BundleArchive {
    pub fn read_manifest_fast(dir: &Path) -> Result<OxpManifest, OxitoneError> {
        let manifest_path = dir.join("oxp.json");
        let meta = fs::symlink_metadata(&manifest_path).map_err(io_err)?;
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(oxp_err(
                "OXP bundle oxp.json must be an ordinary regular file",
            ));
        }
        if meta.len() > MAX_MANIFEST_BYTES as u64 {
            return Err(oxp_err("OXP bundle oxp.json exceeds size budget"));
        }
        let bytes = fs::read(&manifest_path).map_err(io_err)?;
        let manifest: OxpManifest = serde_json::from_slice(&bytes)
            .map_err(|e| oxp_err(format!("invalid oxp.json manifest: {e}")))?;
        validate_manifest(&manifest)?;
        Ok(manifest)
    }

    pub fn open(dir: &Path) -> Result<Self, OxitoneError> {
        let canonical_root = fs::canonicalize(dir).map_err(io_err)?;
        if !canonical_root.is_dir() {
            return Err(oxp_err("OXP bundle path is not a directory"));
        }
        let manifest = Self::read_manifest_fast(&canonical_root)?;
        let mut entry_hashes = BTreeMap::new();
        collect_files(&canonical_root, &canonical_root, "", &mut entry_hashes)?;
        if !entry_hashes.contains_key("oxp.json") {
            return Err(oxp_err("OXP bundle is missing oxp.json"));
        }
        let bundle_sha256 = canonical_bundle_digest(&entry_hashes);
        Ok(Self {
            root: canonical_root,
            manifest,
            entry_hashes,
            bundle_sha256,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn manifest(&self) -> &OxpManifest {
        &self.manifest
    }

    pub fn entry_hashes(&self) -> &BTreeMap<String, String> {
        &self.entry_hashes
    }

    pub fn bundle_sha256_hex(&self) -> &str {
        &self.bundle_sha256
    }

    pub fn entry_path(&self, rel_path: &str) -> Result<PathBuf, OxitoneError> {
        validate_entry_path(rel_path)?;
        let candidate = self.root.join(rel_path);
        let canonical = fs::canonicalize(&candidate).map_err(io_err)?;
        if !canonical.starts_with(&self.root) {
            return Err(oxp_err(format!(
                "OXP bundle entry escapes root: {rel_path:?}"
            )));
        }
        Ok(canonical)
    }

    pub fn read_entry(&self, rel_path: &str) -> Result<Vec<u8>, OxitoneError> {
        let expected = self.entry_hashes.get(rel_path).ok_or_else(|| {
            OxitoneError::new(
                codes::ASSET_UNAVAILABLE,
                format!("missing OXP bundle entry {rel_path:?}"),
            )
        })?;
        let path = self.entry_path(rel_path)?;
        let meta = fs::symlink_metadata(&path).map_err(io_err)?;
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(oxp_err(format!(
                "OXP bundle entry is not an ordinary file: {rel_path:?}"
            )));
        }
        if meta.len() > MAX_ENTRY_BYTES as u64 {
            return Err(oxp_err(format!(
                "OXP bundle entry exceeds size budget: {rel_path:?}"
            )));
        }
        let bytes = fs::read(&path).map_err(io_err)?;
        if !sha256_hex(&bytes).eq_ignore_ascii_case(expected) {
            return Err(oxp_err(format!(
                "OXP bundle entry changed on disk: {rel_path:?}"
            )));
        }
        Ok(bytes)
    }

    pub fn verify_full(&self) -> Result<(), OxitoneError> {
        let mut live_hashes = BTreeMap::new();
        collect_files(&self.root, &self.root, "", &mut live_hashes)?;
        if live_hashes != self.entry_hashes {
            return Err(oxp_err("OXP bundle contents changed on disk"));
        }
        verify_manifest_digests(&self.manifest, |p| live_hashes.get(p).cloned())
    }
}

/// Write an unpacked directory bundle (`*.oxp/`) atomically via a staging directory.
pub fn write_bundle(out_dir: &Path, entries: Vec<PackageEntry>) -> Result<String, OxitoneError> {
    if entries.is_empty() || entries.len() > MAX_ENTRIES {
        return Err(oxp_err("OXP bundle entry count out of bounds"));
    }
    let mut has_manifest = false;
    let mut hashes = BTreeMap::new();
    for entry in &entries {
        validate_entry_path(&entry.path)?;
        if entry.path.split('/').any(|seg| seg == ".DS_Store") {
            return Err(oxp_err("OXP bundle cannot include .DS_Store entries"));
        }
        if entry.data.len() > MAX_ENTRY_BYTES {
            return Err(oxp_err(format!(
                "OXP bundle entry {:?} exceeds size budget",
                entry.path
            )));
        }
        if entry.path == "oxp.json" {
            has_manifest = true;
        }
        if hashes
            .insert(entry.path.clone(), sha256_hex(&entry.data))
            .is_some()
        {
            return Err(oxp_err(format!(
                "duplicate OXP bundle entry {:?}",
                entry.path
            )));
        }
    }
    check_path_collisions(entries.iter().map(|e| e.path.as_str()))?;
    if !has_manifest {
        return Err(oxp_err("OXP bundle requires oxp.json"));
    }
    if let Some(parent) = out_dir.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(io_err)?;
        }
    }
    let nonce = STAGE_NONCE.fetch_add(1, Ordering::Relaxed);
    let staging = out_dir.with_extension(format!("oxp.stage.{}.{nonce}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    let build_res = (|| -> std::io::Result<()> {
        fs::create_dir_all(&staging)?;
        for entry in &entries {
            let dest = staging.join(&entry.path);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&dest, &entry.data)?;
            #[cfg(unix)]
            if entry.executable {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = fs::metadata(&dest)?.permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&dest, perms)?;
            }
        }
        if let Ok(meta) = fs::symlink_metadata(out_dir) {
            if meta.file_type().is_dir() {
                fs::remove_dir_all(out_dir)?;
            } else {
                fs::remove_file(out_dir)?;
            }
        }
        fs::rename(&staging, out_dir)?;
        Ok(())
    })();
    if let Err(err) = build_res {
        let _ = fs::remove_dir_all(&staging);
        return Err(io_err(err));
    }
    Ok(canonical_bundle_digest(&hashes))
}
