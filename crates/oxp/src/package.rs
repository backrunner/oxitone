//! Unified OXP package handle (`Solid` or `Bundle`) and inspection report.

use std::fs;
use std::path::{Path, PathBuf};

use oxitone_core::wire::{OxpManifest, OxpPackageFormat, OxpPresetEntry};
use oxitone_core::{codes, OxitoneError};
use serde::{Deserialize, Serialize};

use crate::bundle::BundleArchive;
use crate::cache::extract_solid_target;
use crate::format::{oxp_err, sha256_hex, validate_entry_path};
use crate::solid::SolidArchive;
use crate::targets::select_target;

/// Inspectable summary of any `.oxp` package (solid file or bundle directory).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OxpInspection {
    pub path: String,
    pub format: OxpPackageFormat,
    pub oxp_sha256: String,
    pub manifest: OxpManifest,
    pub targets: Vec<String>,
    pub has_declarative_ui: bool,
    pub has_types: bool,
    pub preset_count: usize,
    pub entry_count: usize,
}

/// Verified native library path materialized for `dlopen`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializedTarget {
    pub target: String,
    pub library_path: PathBuf,
    pub oxp_sha256: String,
    pub binary_sha256: String,
    pub format: OxpPackageFormat,
}

#[derive(Debug, Clone)]
pub enum OxpPackage {
    Solid(SolidArchive),
    Bundle(BundleArchive),
}

fn io_err(e: std::io::Error) -> OxitoneError {
    OxitoneError::new(codes::ASSET_UNAVAILABLE, e.to_string())
}

impl OxpPackage {
    /// Open either a solid `OXP1` file or an unpacked `*.oxp/` directory bundle.
    pub fn open(path: &Path) -> Result<Self, OxitoneError> {
        let meta = fs::metadata(path).map_err(io_err)?;
        if meta.is_dir() {
            Ok(Self::Bundle(BundleArchive::open(path)?))
        } else {
            Ok(Self::Solid(SolidArchive::open(path)?))
        }
    }

    /// Fast O(1) manifest read for plugin directory scanning (never calls `dlopen`).
    pub fn read_manifest_fast(
        path: &Path,
    ) -> Result<(OxpPackageFormat, OxpManifest), OxitoneError> {
        let meta = fs::metadata(path).map_err(io_err)?;
        if meta.is_dir() {
            Ok((
                OxpPackageFormat::Bundle,
                BundleArchive::read_manifest_fast(path)?,
            ))
        } else {
            Ok((
                OxpPackageFormat::Solid,
                SolidArchive::read_manifest_fast(path)?,
            ))
        }
    }

    pub fn format(&self) -> OxpPackageFormat {
        match self {
            Self::Solid(_) => OxpPackageFormat::Solid,
            Self::Bundle(_) => OxpPackageFormat::Bundle,
        }
    }

    pub fn manifest(&self) -> &OxpManifest {
        match self {
            Self::Solid(a) => a.manifest(),
            Self::Bundle(b) => b.manifest(),
        }
    }

    pub fn oxp_sha256(&self) -> String {
        match self {
            Self::Solid(a) => a.archive_sha256_hex(),
            Self::Bundle(b) => b.bundle_sha256_hex().to_owned(),
        }
    }

    pub fn path(&self) -> &Path {
        match self {
            Self::Solid(a) => a.path(),
            Self::Bundle(b) => b.root(),
        }
    }

    pub fn entry_count(&self) -> usize {
        match self {
            Self::Solid(a) => a.entries().len(),
            Self::Bundle(b) => b.entry_hashes().len(),
        }
    }

    pub fn list_entries(&self) -> Vec<String> {
        let mut names: Vec<String> = match self {
            Self::Solid(a) => a.entries().iter().map(|e| e.path.clone()).collect(),
            Self::Bundle(b) => b.entry_hashes().keys().cloned().collect(),
        };
        names.sort();
        names
    }

    pub fn list_presets(&self) -> &[OxpPresetEntry] {
        self.manifest().presets.as_deref().unwrap_or(&[])
    }

    pub fn read_resource(&self, rel_path: &str) -> Result<Vec<u8>, OxitoneError> {
        validate_entry_path(rel_path)?;
        self.read_entry(rel_path)
    }

    pub fn verify(&self) -> Result<(), OxitoneError> {
        match self {
            Self::Solid(a) => a.verify_full(),
            Self::Bundle(b) => b.verify_full(),
        }
    }

    pub fn read_entry(&self, rel_path: &str) -> Result<Vec<u8>, OxitoneError> {
        match self {
            Self::Solid(a) => a.read_entry(rel_path),
            Self::Bundle(b) => b.read_entry(rel_path),
        }
    }

    pub fn read_declarative_ui(&self) -> Result<Option<serde_json::Value>, OxitoneError> {
        let Some(decl) = self
            .manifest()
            .ui
            .as_ref()
            .and_then(|u| u.declarative.as_ref())
        else {
            return Ok(None);
        };
        let bytes = self.read_entry(&decl.entry)?;
        if !sha256_hex(&bytes).eq_ignore_ascii_case(&decl.sha256) {
            return Err(oxp_err("OXP declarative UI SHA-256 mismatch"));
        }
        let val = serde_json::from_slice(&bytes)
            .map_err(|e| oxp_err(format!("invalid declarative UI JSON: {e}")))?;
        Ok(Some(val))
    }

    pub fn read_types(&self) -> Result<Option<String>, OxitoneError> {
        let Some(types) = self.manifest().types.as_ref() else {
            return Ok(None);
        };
        let bytes = self.read_entry(&types.entry)?;
        if !sha256_hex(&bytes).eq_ignore_ascii_case(&types.sha256) {
            return Err(oxp_err("OXP types declaration SHA-256 mismatch"));
        }
        let text =
            String::from_utf8(bytes).map_err(|_| oxp_err("OXP types declaration is not UTF-8"))?;
        Ok(Some(text))
    }

    pub fn read_preset(&self, id: &str) -> Result<Option<serde_json::Value>, OxitoneError> {
        let Some(presets) = self.manifest().presets.as_ref() else {
            return Ok(None);
        };
        let Some(entry) = presets.iter().find(|p| p.id == id) else {
            return Ok(None);
        };
        let bytes = self.read_entry(&entry.entry)?;
        if !sha256_hex(&bytes).eq_ignore_ascii_case(&entry.sha256) {
            return Err(oxp_err(format!("OXP preset {id:?} SHA-256 mismatch")));
        }
        let val = serde_json::from_slice(&bytes)
            .map_err(|e| oxp_err(format!("invalid preset JSON for {id:?}: {e}")))?;
        Ok(Some(val))
    }

    pub fn inspect(&self) -> OxpInspection {
        let m = self.manifest();
        OxpInspection {
            path: self.path().display().to_string(),
            format: self.format(),
            oxp_sha256: self.oxp_sha256(),
            targets: m.targets.keys().cloned().collect(),
            has_declarative_ui: m.ui.as_ref().and_then(|u| u.declarative.as_ref()).is_some(),
            has_types: m.types.is_some(),
            preset_count: m.presets.as_ref().map_or(0, Vec::len),
            entry_count: self.entry_count(),
            manifest: m.clone(),
        }
    }

    /// Resolve and verify the native binary for `requested_target` (or the host).
    /// Bundles return their in-place canonical file path; solid archives extract
    /// atomically into a read-only content-addressed cache and verify SHA-256.
    pub fn materialize_target(
        &self,
        requested_target: Option<&str>,
        cache_dir: Option<&Path>,
    ) -> Result<MaterializedTarget, OxitoneError> {
        self.manifest().plugin.manifest.check_host_version()?;
        let (target_id, artifact) = select_target(self.manifest(), requested_target)?;
        let oxp_sha256 = self.oxp_sha256();
        match self {
            Self::Bundle(bundle) => {
                let path = bundle.entry_path(&artifact.entry)?;
                let meta = fs::symlink_metadata(&path).map_err(io_err)?;
                if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                    return Err(oxp_err("OXP bundle target binary must be a regular file"));
                }
                let bytes = fs::read(&path).map_err(io_err)?;
                let actual = sha256_hex(&bytes);
                if !actual.eq_ignore_ascii_case(&artifact.sha256) {
                    return Err(oxp_err("OXP bundle target binary SHA-256 mismatch"));
                }
                Ok(MaterializedTarget {
                    target: target_id.to_owned(),
                    library_path: path,
                    oxp_sha256,
                    binary_sha256: actual,
                    format: OxpPackageFormat::Bundle,
                })
            }
            Self::Solid(solid) => {
                extract_solid_target(solid, oxp_sha256, target_id, artifact, cache_dir)
            }
        }
    }
}

/// Inspect any `.oxp` package (solid file or bundle directory) without calling `dlopen`.
pub fn inspect_oxp(path: &Path) -> Result<OxpInspection, OxitoneError> {
    let pkg = OxpPackage::open(path)?;
    pkg.verify()?;
    Ok(pkg.inspect())
}
