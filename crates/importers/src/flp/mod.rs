//! Clean-room FL Studio (`.flp` and Zipped Loop Package `.zip`) importer implementation.

pub mod arrangement;
pub mod automation;
pub mod event_ids;
pub mod mixer;
pub mod notes;
pub mod parser;
mod parser_state;
pub mod raw;
pub mod reader;
pub mod stretch;
pub mod to_ir;
mod to_ir_arrangement;
mod to_ir_automation;
mod to_ir_patterns;
pub mod wrapper;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use oxitone_core::{codes, OxitoneError};

use crate::diagnostics::DiagnosticCollector;
use crate::flp::event_ids::FLHD_MAGIC;
use crate::flp::parser::parse_flp_bytes;
use crate::flp::reader::MAX_FLP_BYTES;
use crate::flp::to_ir::raw_to_ir;
use crate::ir::ImportedProject;
use crate::options::ImportOptions;
use crate::registry::{ImporterDescriptor, ProjectImporter};
use crate::zip_archive::ZipArchive;

/// Multi-format registry entry for FL Studio `.flp` files and `.zip` loop packages.
pub struct FlpImporter;

impl ProjectImporter for FlpImporter {
    fn descriptor(&self) -> ImporterDescriptor {
        ImporterDescriptor {
            format_id: "flp",
            display_name: "FL Studio Project (.flp / zipped loop .zip)",
            extensions: &["flp", "zip"],
        }
    }

    fn can_import(&self, path: &Path, header: &[u8]) -> bool {
        if header.len() >= 4 && &header[..4] == FLHD_MAGIC {
            return true;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase);
        if matches!(ext.as_deref(), Some("flp")) {
            return true;
        }
        if matches!(ext.as_deref(), Some("zip")) && ZipArchive::is_zip_magic(header) {
            return true;
        }
        false
    }

    fn parse(
        &self,
        options: &ImportOptions,
        diagnostics: &mut DiagnosticCollector,
    ) -> Result<ImportedProject, OxitoneError> {
        let path = &options.input_path;
        let meta = fs::metadata(path).map_err(|err| {
            OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                format!("cannot read FLP input: {err}"),
                path.display().to_string(),
            )
        })?;
        if !meta.is_file() {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                "FLP input must be a regular file",
                path.display().to_string(),
            ));
        }
        let max_input = if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
        {
            256 * 1024 * 1024
        } else {
            MAX_FLP_BYTES
        };
        if meta.len() > max_input as u64 {
            return Err(OxitoneError::with_path(
                codes::BUDGET_EXCEEDED,
                format!("input exceeds {max_input} byte limit"),
                path.display().to_string(),
            ));
        }
        let bytes = fs::read(path).map_err(|err| {
            OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                format!("failed to read input file: {err}"),
                path.display().to_string(),
            )
        })?;

        let (flp_bytes, embedded_assets) = if ZipArchive::is_zip_magic(&bytes) {
            extract_flp_zip(bytes, path, diagnostics)?
        } else {
            (bytes, BTreeMap::new())
        };

        let raw = parse_flp_bytes(&flp_bytes)?;
        let source_base_dir = path.parent().map(Path::to_path_buf);
        raw_to_ir(
            &raw,
            options.arrangement.as_ref(),
            embedded_assets,
            source_base_dir,
            diagnostics,
        )
    }
}

fn extract_flp_zip(
    zip_bytes: Vec<u8>,
    path: &Path,
    diagnostics: &mut DiagnosticCollector,
) -> Result<(Vec<u8>, BTreeMap<String, Vec<u8>>), OxitoneError> {
    let archive = ZipArchive::from_bytes(zip_bytes)?;
    let mut flp_entries: Vec<String> = archive
        .entry_names()
        .filter(|name| name.to_ascii_lowercase().ends_with(".flp"))
        .map(ToOwned::to_owned)
        .collect();
    flp_entries.sort();
    let flp_name = flp_entries.first().ok_or_else(|| {
        OxitoneError::with_path(
            codes::INVALID_PROJECT,
            "ZIP archive does not contain an .flp project file",
            path.display().to_string(),
        )
    })?;
    if flp_entries.len() > 1 {
        diagnostics.warn(
            "FLP_ZIP_MULTIPLE_PROJECTS",
            format!(
                "ZIP contains {} .flp files; importing first entry {:?}",
                flp_entries.len(),
                flp_name
            ),
            Some(path.display().to_string()),
        );
    }
    let flp_bytes = archive.read_entry(flp_name)?;
    let mut assets = BTreeMap::new();
    for name in archive.entry_names() {
        if name == flp_name {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if matches!(
            Path::new(&lower).extension().and_then(|s| s.to_str()),
            Some("wav" | "aif" | "aiff" | "flac" | "mp3" | "ogg" | "m4a" | "aac")
        ) {
            assets.insert(name.to_string(), archive.read_entry(name)?);
        }
    }
    Ok((flp_bytes, assets))
}
