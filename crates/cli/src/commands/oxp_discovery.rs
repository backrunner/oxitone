//! Local inspection and declarations never require a registry or JS runtime.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use oxitone_core::{codes, OxitoneError};
use oxitone_oxp::{
    current_target_id, discover_in_dir, global_plugin_dirs, inspect_oxp, select_target,
    DiscoveredOxp, OxpPackage, PluginOrigin,
};
use semver::Version;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Plugins {
    directories: Vec<String>,
    resolve_global: Option<bool>,
    dependencies: BTreeMap<String, Declaration>,
}

/// One plugin may be declared at several versions.
#[derive(Deserialize)]
#[serde(untagged)]
enum Declaration {
    One(Box<Dependency>),
    Many(Vec<Dependency>),
}

impl Declaration {
    fn versions(&self) -> &[Dependency] {
        match self {
            Self::One(dep) => std::slice::from_ref(dep),
            Self::Many(deps) => deps,
        }
    }
}

#[derive(Deserialize)]
struct Dependency {
    version: String,
    path: Option<String>,
    scope: Option<String>,
    sha256: Option<String>,
    #[serde(default)]
    targets: BTreeMap<String, Lock>,
}

#[derive(Deserialize)]
struct Lock {
    sha256: String,
}

fn invalid(message: impl Into<String>) -> OxitoneError {
    OxitoneError::new(codes::INVALID_PROJECT, message)
}

fn settings(root: &Path) -> Result<Plugins, OxitoneError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Config {
        format_version: u32,
        #[serde(default)]
        plugins: Plugins,
    }
    let path = root.join("oxitone.json");
    if !path.try_exists().map_err(|e| invalid(e.to_string()))? {
        return Ok(Plugins::default());
    }
    let bytes = std::fs::read(path).map_err(|e| invalid(e.to_string()))?;
    let config: Config = serde_json::from_slice(&bytes).map_err(|e| invalid(e.to_string()))?;
    if config.format_version != 1 {
        return Err(OxitoneError::new(
            codes::PROTOCOL_VERSION_UNSUPPORTED,
            "unsupported oxitone.json formatVersion",
        ));
    }
    Ok(config.plugins)
}

fn project_path(root: &Path, path: &str) -> Result<PathBuf, OxitoneError> {
    if path.is_empty()
        || Path::new(path)
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(invalid("invalid project OXP path"));
    }
    let candidate = root.join(path);
    if candidate.try_exists().map_err(|e| invalid(e.to_string()))? {
        let canonical = candidate
            .canonicalize()
            .map_err(|e| invalid(e.to_string()))?;
        if !canonical.starts_with(root.canonicalize().map_err(|e| invalid(e.to_string()))?) {
            return Err(invalid("OXP path escapes project root"));
        }
    }
    Ok(candidate)
}

pub(super) fn compatible(item: &DiscoveredOxp) -> bool {
    item.manifest.plugin.manifest.check_host_version().is_ok()
        && select_target(&item.manifest, None).is_ok()
}

pub(super) fn discover_plugins(
    root: &Path,
    global_only: bool,
) -> Result<(Vec<DiscoveredOxp>, Plugins), OxitoneError> {
    let mut items = Vec::new();
    let mut config = Plugins::default();
    if !global_only {
        config = settings(root)?;
        let mut seen = BTreeSet::new();
        for dir in config
            .directories
            .iter()
            .map(String::as_str)
            .chain(["plugins"])
        {
            let path = project_path(root, dir)?;
            if seen.insert(path.clone()) {
                items.extend(discover_in_dir(&path, PluginOrigin::Project));
            }
        }
    }
    if config.resolve_global != Some(false) {
        for dir in global_plugin_dirs() {
            items.extend(discover_in_dir(&dir, PluginOrigin::Global));
        }
    }
    Ok((items, config))
}

fn matches(item: &DiscoveredOxp, dep: &Dependency) -> Result<bool, OxitoneError> {
    match (dep.scope.as_deref(), item.origin) {
        (Some("global"), PluginOrigin::Project) | (Some("project"), PluginOrigin::Global) => {
            return Ok(false)
        }
        (Some("global" | "project" | "auto") | None, _) => (),
        _ => return Err(invalid("invalid OXP dependency scope")),
    }
    let version = Version::parse(&item.manifest.plugin.manifest.plugin_version)
        .map_err(|e| invalid(e.to_string()))?;
    let req = oxitone_oxp::resolver::version_requirement(&dep.version)?;
    if !req.matches(&version) {
        return Ok(false);
    }
    let (target, artifact) = select_target(&item.manifest, None)?;
    if dep
        .targets
        .get(target)
        .or_else(|| dep.targets.get(current_target_id()))
        .is_some_and(|lock| lock.sha256 != artifact.sha256)
    {
        return Ok(false);
    }
    if let Some(hash) = &dep.sha256 {
        if OxpPackage::open(&item.path)?.oxp_sha256() != *hash {
            return Ok(false);
        }
    }
    inspect_oxp(&item.path)?;
    Ok(true)
}

fn declared_package(root: &Path, id: &str, path: &str) -> Result<DiscoveredOxp, OxitoneError> {
    let path = project_path(root, path)?;
    let (format, manifest) = OxpPackage::read_manifest_fast(&path)?;
    if manifest.plugin.manifest.plugin_id != id {
        return Err(invalid("OXP path declares a different ID"));
    }
    Ok(DiscoveredOxp {
        path,
        format,
        manifest,
        origin: PluginOrigin::Project,
    })
}

/// Every declared version first, then the other installed ones. Repeated versions are left to
/// the generator, which keeps the first.
pub(super) fn for_typegen(root: &Path) -> Result<Vec<DiscoveredOxp>, OxitoneError> {
    let (mut items, config) = discover_plugins(root, false)?;
    items.retain(compatible);
    items.sort_by(|a, b| {
        let version = |i: &DiscoveredOxp| {
            Version::parse(&i.manifest.plugin.manifest.plugin_version).expect("validated manifest")
        };
        (a.origin == PluginOrigin::Global)
            .cmp(&(b.origin == PluginOrigin::Global))
            .then_with(|| version(b).cmp_precedence(&version(a)))
    });
    let mut selected = Vec::new();
    for (id, declaration) in &config.dependencies {
        for dep in declaration.versions() {
            let declared = match &dep.path {
                Some(path) => vec![declared_package(root, id, path)?],
                None => items
                    .iter()
                    .filter(|i| i.manifest.plugin.manifest.plugin_id == *id)
                    .cloned()
                    .collect(),
            };
            let mut found = None;
            for item in declared {
                if compatible(&item) && matches(&item, dep)? {
                    found = Some(item);
                    break;
                }
            }
            selected.push(found.ok_or_else(|| {
                OxitoneError::new(
                    codes::ASSET_UNAVAILABLE,
                    format!("unable to resolve OXP dependency {id} {}", dep.version),
                )
            })?);
        }
    }
    selected.extend(items);
    Ok(selected)
}
