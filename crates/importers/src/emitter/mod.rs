//! Output emission orchestrator for TypeScript projects, portable snapshots, and import reports.

pub mod fs_atomic;
pub mod identifiers;
pub mod snapshot;
pub mod ts_arrangement;
pub mod ts_automation;
pub mod ts_channels;
pub mod ts_effects;
pub mod ts_instruments;
pub mod ts_mix;
pub mod ts_patterns;
pub mod ts_project;

use std::path::PathBuf;

use oxitone_core::{codes, OxitoneError};

use crate::diagnostics::ImportReport;
use crate::mapper::MappedProject;
use crate::options::{ImportOptions, OutputFormat};

/// Paths written during emission.
#[derive(Debug)]
pub struct EmittedArtifacts {
    pub ts_entry: Option<PathBuf>,
    pub snapshot_path: Option<PathBuf>,
    pub report_path: PathBuf,
}

/// Write requested project artifacts (`ts`, `snapshot`, or `both`) plus `import-report.json`.
pub fn emit_all(
    mapped: &MappedProject,
    options: &ImportOptions,
    report: &ImportReport,
) -> Result<EmittedArtifacts, OxitoneError> {
    let ts_entry = match options.output_format {
        OutputFormat::Ts | OutputFormat::Both => {
            Some(ts_project::emit_ts_project(mapped, &options.output_dir)?)
        }
        OutputFormat::Snapshot => None,
    };
    let snapshot_path = match options.output_format {
        OutputFormat::Snapshot | OutputFormat::Both => Some(snapshot::emit_portable_snapshot(
            &mapped.snapshot,
            &options.output_dir,
        )?),
        OutputFormat::Ts => None,
    };

    let report_path = options
        .report_path
        .clone()
        .unwrap_or_else(|| options.output_dir.join("import-report.json"));
    let report_json = serde_json::to_string_pretty(report).map_err(|err| {
        OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("failed to serialize import report: {err}"),
        )
    })?;
    fs_atomic::write_text_atomic(&report_path, &format!("{report_json}\n"))?;

    Ok(EmittedArtifacts {
        ts_entry,
        snapshot_path,
        report_path,
    })
}
