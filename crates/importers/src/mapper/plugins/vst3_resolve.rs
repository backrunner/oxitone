//! Local VST3 bundle resolution and `VST3HOST_STATE` extraction for third-party wrapped plugins.

use std::path::{Path, PathBuf};

use crate::emitter::fs_atomic::write_bytes_atomic;
use crate::flp::wrapper::encode_vst3_host_state;
use crate::ir::{ImportedExternalPlugin, ImportedExternalPluginFormat};
use crate::options::{OutputFormat, PluginImportMode};

/// Resolved local VST3 binding emitted into TypeScript via `oxitone/vst3` when installed.
#[derive(Debug, Clone)]
pub struct MappedVst3Binding {
    pub display_name: String,
    pub vendor: Option<String>,
    pub bundle_path: String,
    pub class_id: String,
    /// Relative asset path under `<out>/assets/vst3/<name>.state.bin`, if raw state was persisted.
    pub state_asset_rel: Option<String>,
}

/// Attempt to locate a matching local `.vst3` bundle for an [`ImportedExternalPlugin`].
///
/// Only searches local OS VST3 directories when `mode == PluginImportMode::Auto`.
/// Never executes or opens external plugin binaries during import.
pub fn resolve_local_vst3(
    ext: &ImportedExternalPlugin,
    mode: PluginImportMode,
    output_format: OutputFormat,
    extra_search_dirs: &[PathBuf],
    output_dir: &Path,
    slot_slug: &str,
) -> Option<MappedVst3Binding> {
    if mode == PluginImportMode::PortableOxp || ext.format != ImportedExternalPluginFormat::Vst3 {
        return None;
    }
    let class_id = ext.vst3_class_id.as_ref()?;
    if class_id.len() != 32 || !class_id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }

    let bundle_path = find_matching_vst3_bundle(ext, extra_search_dirs)?;
    let display_name = ext
        .name
        .clone()
        .or_else(|| {
            bundle_path
                .file_stem()
                .and_then(|s| s.to_str())
                .map(ToOwned::to_owned)
        })
        .unwrap_or_else(|| "VST3 Plugin".to_string());

    let state_asset_rel = if output_format == OutputFormat::Snapshot {
        None
    } else {
        ext.vst3_component_state
            .as_deref()
            .and_then(|comp| encode_vst3_host_state(comp, ext.vst3_controller_state.as_deref()))
            .and_then(|envelope| write_state_asset(output_dir, slot_slug, &envelope))
    };

    Some(MappedVst3Binding {
        display_name,
        vendor: ext.vendor.clone(),
        bundle_path: bundle_path.display().to_string(),
        class_id: class_id.to_ascii_uppercase(),
        state_asset_rel,
    })
}

fn find_matching_vst3_bundle(
    ext: &ImportedExternalPlugin,
    extra_search_dirs: &[PathBuf],
) -> Option<PathBuf> {
    // 1. Direct absolute path if this project was authored on the same OS/machine.
    if let Some(raw) = &ext.source_path {
        let p = Path::new(raw);
        if p.is_absolute() && is_vst3_bundle(p) {
            return Some(p.to_path_buf());
        }
    }

    // 2. Match target bundle filename in caller-supplied and standard OS VST3 directories.
    let mut target_names: Vec<String> = Vec::new();
    if let Some(raw) = &ext.source_path {
        let norm = raw.replace('\\', "/");
        if let Some(base) = norm.rsplit('/').next() {
            if base.to_ascii_lowercase().ends_with(".vst3") {
                target_names.push(base.to_string());
            }
        }
    }
    if let Some(name) = &ext.name {
        let candidate = format!("{name}.vst3");
        if !target_names
            .iter()
            .any(|t| t.eq_ignore_ascii_case(&candidate))
        {
            target_names.push(candidate);
        }
    }
    if target_names.is_empty() {
        return None;
    }

    let mut roots: Vec<PathBuf> = extra_search_dirs.to_vec();
    roots.extend(default_vst3_dirs());
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        if let Some(found) = find_bundle_in_dir(&root, &target_names, 2) {
            return Some(found);
        }
    }
    None
}

fn default_vst3_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(home).join("Library/Audio/Plug-Ins/VST3"));
        }
        dirs.push(PathBuf::from("/Library/Audio/Plug-Ins/VST3"));
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(home).join(".vst3"));
        }
        dirs.push(PathBuf::from("/usr/lib/vst3"));
        dirs.push(PathBuf::from("/usr/local/lib/vst3"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(common) = std::env::var_os("CommonProgramFiles") {
            dirs.push(PathBuf::from(common).join("VST3"));
        }
    }
    dirs
}

fn find_bundle_in_dir(dir: &Path, target_names: &[String], depth: usize) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
            if target_names.iter().any(|t| fname.eq_ignore_ascii_case(t)) && is_vst3_bundle(&path) {
                return Some(path);
            }
            if depth > 0
                && path.is_dir()
                && !path.is_symlink()
                && !fname.to_ascii_lowercase().ends_with(".vst3")
            {
                subdirs.push(path);
            }
        }
    }
    subdirs.sort();
    for sub in subdirs {
        if let Some(found) = find_bundle_in_dir(&sub, target_names, depth - 1) {
            return Some(found);
        }
    }
    None
}

fn is_vst3_bundle(path: &Path) -> bool {
    path.exists()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("vst3"))
}

fn write_state_asset(output_dir: &Path, slug: &str, bytes: &[u8]) -> Option<String> {
    let dir = output_dir.join("assets").join("vst3");
    let safe: String = slug
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let filename = format!("{safe}.state.bin");
    write_bytes_atomic(&dir.join(&filename), bytes).ok()?;
    Some(format!("assets/vst3/{filename}"))
}
