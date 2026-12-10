//! Cross-architecture target identifiers and host target selection for OXP 1.0.

use oxitone_core::wire::{OxpManifest, OxpTargetArtifact};
use oxitone_core::{codes, OxitoneError};

pub const KNOWN_TARGETS: &[&str] = &[
    "darwin-universal",
    "darwin-arm64",
    "darwin-x86_64",
    "windows-x86_64",
    "windows-arm64",
    "linux-x86_64-gnu",
    "linux-arm64-gnu",
    "linux-x86_64-musl",
    "linux-arm64-musl",
    "wasm32-oxp",
];

pub fn is_valid_target_id(target: &str) -> bool {
    KNOWN_TARGETS.contains(&target)
}

/// Primary canonical target ID for the running host architecture.
pub fn current_target_id() -> &'static str {
    current_host_targets()[0]
}

/// Priority-ordered candidate target IDs compatible with the running host.
pub fn current_host_targets() -> &'static [&'static str] {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        &["darwin-arm64", "darwin-universal"]
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        &["darwin-x86_64", "darwin-universal"]
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        &["windows-x86_64"]
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        &["windows-arm64"]
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "musl"))]
    {
        &["linux-x86_64-musl", "linux-x86_64-gnu"]
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64", not(target_env = "musl")))]
    {
        &["linux-x86_64-gnu", "linux-x86_64-musl"]
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "musl"))]
    {
        &["linux-arm64-musl", "linux-arm64-gnu"]
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64", not(target_env = "musl")))]
    {
        &["linux-arm64-gnu", "linux-arm64-musl"]
    }
    #[cfg(target_family = "wasm")]
    {
        &["wasm32-oxp"]
    }
}

/// Default binary format string for a given OXP target ID (`cdylib` or `wasm`).
pub fn default_binary_format(target: &str) -> &'static str {
    if target == "wasm32-oxp" {
        "wasm"
    } else {
        "cdylib"
    }
}

/// Default binary filename extension for a given OXP target ID.
pub fn target_library_extension(target: &str) -> &'static str {
    match target {
        "darwin-universal" | "darwin-arm64" | "darwin-x86_64" => ".dylib",
        "windows-x86_64" | "windows-arm64" => ".dll",
        "wasm32-oxp" => ".wasm",
        _ => ".so",
    }
}

/// Canonical filename for a plugin binary inside `binaries/<target>/`.
pub fn default_binary_filename(plugin_id: &str, target: &str) -> String {
    let stem: String = plugin_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let ext = target_library_extension(target);
    if target.starts_with("windows-") || target == "wasm32-oxp" {
        format!("{stem}{ext}")
    } else {
        format!("lib{stem}{ext}")
    }
}

/// Select the best matching target artifact from an `OxpManifest`.
pub fn select_target<'a>(
    manifest: &'a OxpManifest,
    requested: Option<&str>,
) -> Result<(&'a str, &'a OxpTargetArtifact), OxitoneError> {
    if let Some(req) = requested {
        let (k, v) = manifest.targets.get_key_value(req).ok_or_else(|| {
            OxitoneError::new(
                codes::ASSET_UNAVAILABLE,
                format!(
                    "OXP package {} does not contain requested target {:?}",
                    manifest.plugin.manifest.plugin_id, req
                ),
            )
        })?;
        return Ok((k.as_str(), v));
    }
    for &candidate in current_host_targets() {
        if let Some((k, v)) = manifest.targets.get_key_value(candidate) {
            return Ok((k.as_str(), v));
        }
    }
    let available: Vec<&str> = manifest.targets.keys().map(String::as_str).collect();
    Err(OxitoneError::new(
        codes::ASSET_UNAVAILABLE,
        format!(
            "OXP package {} has no binary for host {:?} (available: {:?})",
            manifest.plugin.manifest.plugin_id,
            current_host_targets(),
            available
        ),
    ))
}
