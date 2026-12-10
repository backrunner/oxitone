//! Lossless format conversion between solid `OXP1` binaries and unpacked `.oxp/` bundles.

use std::collections::BTreeSet;
use std::path::Path;

use oxitone_core::wire::OxpPackageFormat;
use oxitone_core::OxitoneError;

use crate::bundle::write_bundle;
use crate::format::{oxp_err, PackageEntry, SectionKind, SolidWriteOptions};
use crate::pack::{OxpPackFormat, PackResult};
use crate::package::OxpPackage;
use crate::solid::write_solid;

fn classify_entry(pkg: &OxpPackage, path: &str) -> (SectionKind, bool) {
    if path == "oxp.json" {
        return (SectionKind::Manifest, false);
    }
    let manifest = pkg.manifest();
    for (target_id, art) in &manifest.targets {
        if art.entry == path {
            let executable = target_id != "wasm32-oxp";
            return (SectionKind::Binary, executable);
        }
    }
    if manifest
        .ui
        .as_ref()
        .and_then(|u| u.declarative.as_ref())
        .is_some_and(|d| d.entry == path)
        || path.starts_with("ui/")
    {
        return (SectionKind::Ui, false);
    }
    if manifest.types.as_ref().is_some_and(|t| t.entry == path) || path.starts_with("types/") {
        return (SectionKind::Types, false);
    }
    if manifest
        .presets
        .as_ref()
        .is_some_and(|ps| ps.iter().any(|p| p.entry == path))
        || path.starts_with("presets/")
    {
        return (SectionKind::Preset, false);
    }
    (SectionKind::Resource, false)
}

/// Convert a verified `.oxp` package between solid `OXP1` and unpacked directory bundle formats.
///
/// Every entry payload (including `oxp.json`, all target binaries, UI, types, presets, and
/// resources) is verified and copied losslessly without re-signing or modifying content hashes.
pub fn convert_oxp(
    input_path: &Path,
    output_path: &Path,
    format: OxpPackFormat,
) -> Result<PackResult, OxitoneError> {
    if input_path == output_path {
        return Err(oxp_err(
            "convert_oxp input and output paths must be distinct",
        ));
    }
    let pkg = OxpPackage::open(input_path)?;
    pkg.verify()?;

    let entry_paths: BTreeSet<String> = pkg.list_entries().into_iter().collect();
    let mut entries = Vec::with_capacity(entry_paths.len());
    for rel_path in entry_paths {
        let data = pkg.read_entry(&rel_path)?;
        let (kind, executable) = classify_entry(&pkg, &rel_path);
        entries.push(PackageEntry {
            path: rel_path,
            kind,
            executable,
            data,
        });
    }
    let entry_count = entries.len();
    let manifest = pkg.manifest().clone();
    let (pkg_format, oxp_sha256) = match format {
        OxpPackFormat::Solid(opts) => (
            OxpPackageFormat::Solid,
            write_solid(output_path, entries, opts)?,
        ),
        OxpPackFormat::Bundle => (
            OxpPackageFormat::Bundle,
            write_bundle(output_path, entries)?,
        ),
    };
    Ok(PackResult {
        output_path: output_path.to_path_buf(),
        format: pkg_format,
        oxp_sha256,
        manifest,
        entry_count,
    })
}

/// Convenience helper for converting directly to a solid `OXP1` file with default options.
pub fn bundle_to_solid(input_path: &Path, output_path: &Path) -> Result<PackResult, OxitoneError> {
    convert_oxp(
        input_path,
        output_path,
        OxpPackFormat::Solid(SolidWriteOptions::default()),
    )
}

/// Convenience helper for converting directly to an unpacked `.oxp/` directory bundle.
pub fn solid_to_bundle(input_path: &Path, output_path: &Path) -> Result<PackResult, OxitoneError> {
    convert_oxp(input_path, output_path, OxpPackFormat::Bundle)
}
