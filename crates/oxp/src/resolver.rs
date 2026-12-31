//! Node.js-style project-local + global `.oxp` discovery and resolution.
//!
//! Resolution order for `PluginScope::Auto`:
//! 1. Project-local directories (e.g. `<projectRoot>/plugins/`, `oxitone.json` `plugins.directories`)
//! 2. Global plugin directories (`OXITONE_PLUGINS_DIR` + OS standard user/system directories)
//!
//! Scanning uses O(1) manifest reads and never invokes `dlopen`.

use std::fs;
use std::path::{Path, PathBuf};

use oxitone_core::wire::{OxpManifest, OxpPackageFormat};
use oxitone_core::{codes, OxitoneError};
use semver::{Version, VersionReq};

use crate::package::OxpPackage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginScope {
    Auto,
    Project,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginOrigin {
    Project,
    Global,
}

#[derive(Debug, Clone)]
pub struct DiscoveredOxp {
    pub path: PathBuf,
    pub format: OxpPackageFormat,
    pub origin: PluginOrigin,
    pub manifest: OxpManifest,
}

/// Global `.oxp` search directories in priority order (env override first, then OS standard dirs).
pub fn global_plugin_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(env_dirs) = std::env::var("OXITONE_PLUGINS_DIR") {
        for part in std::env::split_paths(&env_dirs) {
            if !part.as_os_str().is_empty() {
                dirs.push(part);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                dirs.push(PathBuf::from(home).join("Library/Audio/Plug-Ins/Oxitone"));
            }
        }
        dirs.push(PathBuf::from("/Library/Audio/Plug-Ins/Oxitone"));
    }
    #[cfg(target_os = "linux")]
    {
        let xdg = std::env::var("XDG_DATA_HOME")
            .ok()
            .filter(|v| !v.is_empty());
        if let Some(xdg) = xdg {
            dirs.push(PathBuf::from(xdg).join("oxitone/plugins"));
        } else if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                dirs.push(PathBuf::from(home).join(".local/share/oxitone/plugins"));
            }
        }
        dirs.push(PathBuf::from("/usr/local/share/oxitone/plugins"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.is_empty() {
                dirs.push(PathBuf::from(local).join("Oxitone\\Plugins"));
            }
        }
        if let Ok(common) = std::env::var("CommonProgramFiles") {
            if !common.is_empty() {
                dirs.push(PathBuf::from(common).join("Oxitone\\Plugins"));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    dirs
}

/// Scan a single directory for `*.oxp` files and `*.oxp/` bundles using fast manifest reads.
pub fn discover_in_dir(dir: &Path, origin: PluginOrigin) -> Vec<DiscoveredOxp> {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = read_dir
        .filter_map(|e| {
            let entry = e.ok()?;
            let ty = entry.file_type().ok()?;
            (ty.is_file() || ty.is_dir()).then(|| entry.path())
        })
        .filter(|p| p.extension().is_some_and(|ext| ext == "oxp"))
        .collect();
    paths.sort();
    let mut found = Vec::new();
    for path in paths {
        if let Ok((format, manifest)) = OxpPackage::read_manifest_fast(&path) {
            found.push(DiscoveredOxp {
                path,
                format,
                origin,
                manifest,
            });
        }
    }
    found
}

/// Bare complete versions pin exactly. Commas and spaces both join constraints.
pub fn version_requirement(range: &str) -> Result<VersionReq, OxitoneError> {
    let range = range.trim();
    if matches!(range, "latest" | "*") {
        return Ok(VersionReq::STAR);
    }
    let invalid = || {
        OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("invalid plugin version requirement {range:?}"),
        )
    };
    let normalized = range.replace(',', " ");
    let mut tokens = normalized.split_whitespace();
    let mut parts = Vec::new();
    while let Some(token) = tokens.next() {
        if matches!(token, ">" | ">=" | "<" | "<=" | "=" | "~" | "^") {
            parts.push(format!("{token}{}", tokens.next().ok_or_else(invalid)?));
        } else if Version::parse(token).is_ok() {
            parts.push(format!("={token}"));
        } else {
            parts.push(token.to_owned());
        }
    }
    VersionReq::parse(&parts.join(", ")).map_err(|_| invalid())
}

/// Resolve a plugin ID (and optional semver range) across project-local and global directories.
/// Project-local packages shadow global packages when `scope == PluginScope::Auto`.
pub fn resolve_plugin(
    plugin_id: &str,
    version_req: Option<&str>,
    scope: PluginScope,
    project_dirs: &[PathBuf],
    global_dirs: &[PathBuf],
) -> Result<DiscoveredOxp, OxitoneError> {
    let req = version_requirement(version_req.unwrap_or("*"))?;
    let mut search_sets: Vec<(PluginOrigin, &[PathBuf])> = Vec::new();
    match scope {
        PluginScope::Auto => {
            search_sets.push((PluginOrigin::Project, project_dirs));
            search_sets.push((PluginOrigin::Global, global_dirs));
        }
        PluginScope::Project => search_sets.push((PluginOrigin::Project, project_dirs)),
        PluginScope::Global => search_sets.push((PluginOrigin::Global, global_dirs)),
    }
    let mut incompatible = None;
    for (origin, dirs) in search_sets {
        let mut best: Option<(Version, DiscoveredOxp)> = None;
        for dir in dirs {
            for item in discover_in_dir(dir, origin) {
                let pm = &item.manifest.plugin.manifest;
                if pm.plugin_id != plugin_id {
                    continue;
                }
                let Ok(ver) = Version::parse(&pm.plugin_version) else {
                    continue;
                };
                if !req.matches(&ver) {
                    continue;
                }
                if let Err(err) = pm
                    .check_host_version()
                    .and_then(|_| crate::select_target(&item.manifest, None).map(|_| ()))
                {
                    incompatible.get_or_insert(err);
                    continue;
                }
                if best
                    .as_ref()
                    .is_none_or(|(b, _)| ver.cmp_precedence(b).is_gt())
                {
                    best = Some((ver, item));
                }
            }
        }
        if let Some((_, found)) = best {
            return Ok(found);
        }
    }
    if let Some(error) = incompatible {
        return Err(error);
    }
    Err(OxitoneError::new(
        codes::ASSET_UNAVAILABLE,
        format!("unable to resolve OXP plugin {plugin_id:?} (scope: {scope:?})"),
    ))
}
