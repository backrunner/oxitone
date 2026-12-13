//! Portable `.oxitone` project directory and snapshot loader.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use oxitone_core::wire::{decode_project_snapshot, ProjectSnapshot};
use oxitone_core::{
    check_project_format_version, check_protocol_version, codes, OxitoneError,
    PROJECT_FORMAT_VERSION as CORE_PROJECT_FORMAT_VERSION,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Current portable project manifest format version.
pub const PROJECT_FORMAT_VERSION: &str = CORE_PROJECT_FORMAT_VERSION;
const MANIFEST_FILENAME: &str = "oxitone.project.json";

/// Verified project snapshot paired with its asset resolution directory.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedProject {
    pub snapshot: ProjectSnapshot,
    pub asset_base_dir: PathBuf,
}

impl LoadedProject {
    /// Load and validate a portable project directory or its `oxitone.project.json`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, OxitoneError> {
        let input = path.as_ref();
        validate_local_path(input, "project path")?;
        let (root, manifest_path) = resolve_project_paths(input);
        let text = read_text(&manifest_path)?;
        let raw: Value = serde_json::from_str(&text).map_err(|_| {
            OxitoneError::with_path(
                codes::INVALID_PROJECT,
                "malformed project JSON",
                manifest_path.display().to_string(),
            )
        })?;
        let obj = raw.as_object().ok_or_else(|| {
            OxitoneError::new(
                codes::PROTOCOL_VERSION_UNSUPPORTED,
                "unsupported project formatVersion",
            )
        })?;
        let format_version = obj
            .get("formatVersion")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                OxitoneError::new(
                    codes::PROTOCOL_VERSION_UNSUPPORTED,
                    "unsupported project formatVersion",
                )
            })?;
        check_project_format_version(format_version)?;
        let protocol_version = obj
            .get("protocolVersion")
            .and_then(Value::as_str)
            .ok_or_else(|| OxitoneError::new(codes::INVALID_PROJECT, "missing protocolVersion"))?;
        check_protocol_version(protocol_version)?;
        let project_id = obj
            .get("projectId")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    "invalid project manifest",
                    MANIFEST_FILENAME,
                )
            })?;

        let snapshot = decode_project_snapshot(&text)?;
        if project_id != snapshot.id {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                "projectId does not match snapshot id",
                MANIFEST_FILENAME,
            ));
        }
        check_resource_references(&snapshot)?;
        verify_portable_assets(&root, &snapshot)?;

        Ok(Self {
            snapshot,
            asset_base_dir: root,
        })
    }

    /// Load a standalone `ProjectSnapshot` JSON file and resolve assets relative to its directory.
    pub fn from_snapshot_file(path: impl AsRef<Path>) -> Result<Self, OxitoneError> {
        let input = path.as_ref();
        validate_local_path(input, "snapshot path")?;
        let text = read_text(input)?;
        let snapshot = decode_project_snapshot(&text)?;
        check_resource_references(&snapshot)?;
        let asset_base_dir = input
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        Ok(Self {
            snapshot,
            asset_base_dir,
        })
    }
}

pub(crate) fn validate_local_path(path: &Path, label: &str) -> Result<(), OxitoneError> {
    let raw = path.as_os_str();
    if raw.is_empty() || path.to_string_lossy().contains('\0') {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("{label} must be a nonempty local path"),
        ));
    }
    Ok(())
}

fn resolve_project_paths(input: &Path) -> (PathBuf, PathBuf) {
    if input.file_name() == Some(OsStr::new(MANIFEST_FILENAME)) && !input.is_dir() {
        let root = input
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        (root, input.to_path_buf())
    } else {
        (input.to_path_buf(), input.join(MANIFEST_FILENAME))
    }
}

fn read_text(path: &Path) -> Result<String, OxitoneError> {
    std::fs::read_to_string(path).map_err(|error| {
        OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!("failed to read project file: {error}"),
            path.display().to_string(),
        )
    })
}

fn check_resource_references(snapshot: &ProjectSnapshot) -> Result<(), OxitoneError> {
    let ids: HashSet<&str> = snapshot.samples.iter().map(|s| s.id.as_str()).collect();
    let plugins = snapshot
        .channels
        .iter()
        .flat_map(|c| {
            std::iter::once(c.instrument.resources.as_ref())
                .chain(c.effect_chain.iter().map(|e| e.resources.as_ref()))
        })
        .chain(
            snapshot
                .mixer_channels
                .iter()
                .flat_map(|bus| bus.inserts.iter().map(|e| e.resources.as_ref())),
        );
    for resources in plugins.flatten() {
        for id in resources.values() {
            if !ids.contains(id.as_str()) {
                return Err(OxitoneError::new(
                    codes::INVALID_PROJECT,
                    format!("unknown sample resource: {id}"),
                ));
            }
        }
    }
    Ok(())
}

fn verify_portable_assets(root: &Path, snapshot: &ProjectSnapshot) -> Result<(), OxitoneError> {
    let canonical_root = std::fs::canonicalize(root).map_err(|error| {
        OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!("failed to access project directory: {error}"),
            root.display().to_string(),
        )
    })?;

    for sample in &snapshot.samples {
        let uri = &sample.asset_uri;
        if uri.is_empty()
            || uri.contains('\0')
            || uri.contains('\\')
            || uri.starts_with('/')
            || Path::new(uri).is_absolute()
            || uri.split('/').any(|part| part == "..")
        {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "portable assets must use relative paths inside the project",
            ));
        }

        let mut current = root.to_path_buf();
        let mut saw_normal = false;
        for component in Path::new(uri).components() {
            match component {
                Component::CurDir => continue,
                Component::Normal(segment) => {
                    saw_normal = true;
                    current.push(segment);
                }
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(OxitoneError::new(
                        codes::INVALID_PROJECT,
                        "portable assets must use relative paths inside the project",
                    ));
                }
            }
            let meta = std::fs::symlink_metadata(&current).map_err(|error| {
                OxitoneError::with_path(
                    codes::ASSET_UNAVAILABLE,
                    format!("missing project asset: {error}"),
                    current.display().to_string(),
                )
            })?;
            if meta.file_type().is_symlink() {
                return Err(OxitoneError::new(
                    codes::INVALID_PROJECT,
                    "portable assets must not traverse symbolic links",
                ));
            }
        }
        if !saw_normal {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "portable assets must name a file inside the project",
            ));
        }
        let final_meta = std::fs::symlink_metadata(&current).map_err(|error| {
            OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                format!("missing project asset: {error}"),
                current.display().to_string(),
            )
        })?;
        if !final_meta.file_type().is_file() {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "portable asset must be a regular file",
            ));
        }

        let canonical_asset = std::fs::canonicalize(&current).map_err(|error| {
            OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                format!("failed to resolve asset: {error}"),
                current.display().to_string(),
            )
        })?;
        if !canonical_asset.starts_with(&canonical_root) {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "asset resolves outside project directory",
            ));
        }

        let actual_sha = file_sha256_hex(&canonical_asset)?;
        if sample.sha256.len() != 64 || !actual_sha.eq_ignore_ascii_case(&sample.sha256) {
            return Err(OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                "sample content hash does not match manifest",
                canonical_asset.display().to_string(),
            ));
        }
    }
    Ok(())
}

fn file_sha256_hex(path: &Path) -> Result<String, OxitoneError> {
    let mut file = File::open(path).map_err(|error| {
        OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!("failed to read asset: {error}"),
            path.display().to_string(),
        )
    })?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file.read(&mut buf).map_err(|error| {
            OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                format!("failed to hash asset: {error}"),
                path.display().to_string(),
            )
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(oxitone_core::digest::sha256_text(hasher.finalize()))
}
