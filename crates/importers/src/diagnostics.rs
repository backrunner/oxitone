//! Structured import diagnostics and summary report emitted alongside imported projects.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Severity of a single import diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

/// Stable, machine-readable diagnostic record produced during import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportDiagnostic {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
}

/// High-level conversion counts included in `import-report.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub channels: usize,
    pub samples: usize,
    pub mixer_buses: usize,
    pub patterns: usize,
    pub tracks: usize,
    pub pattern_clips: usize,
    pub sample_clips: usize,
    pub automation_lanes: usize,
    pub automation_clips: usize,
    pub markers: usize,
    pub warnings: usize,
    pub infos: usize,
}

/// Complete report persisted to `import-report.json` and returned by [`crate::import_project`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub format_version: u32,
    pub source_format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_version: Option<String>,
    pub output_dir: String,
    pub verified: bool,
    pub summary: ImportSummary,
    pub warning_counts: BTreeMap<String, usize>,
    pub diagnostics: Vec<ImportDiagnostic>,
}

/// Accumulator passed through parser, IR normalization, and mapper stages.
#[derive(Debug, Default, Clone)]
pub struct DiagnosticCollector {
    items: Vec<ImportDiagnostic>,
}

impl DiagnosticCollector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn warn(
        &mut self,
        code: impl Into<String>,
        message: impl Into<String>,
        source_path: Option<String>,
    ) {
        self.items.push(ImportDiagnostic {
            code: code.into(),
            severity: DiagnosticSeverity::Warning,
            message: message.into(),
            source_path,
        });
    }

    pub fn info(
        &mut self,
        code: impl Into<String>,
        message: impl Into<String>,
        source_path: Option<String>,
    ) {
        self.items.push(ImportDiagnostic {
            code: code.into(),
            severity: DiagnosticSeverity::Info,
            message: message.into(),
            source_path,
        });
    }

    pub fn items(&self) -> &[ImportDiagnostic] {
        &self.items
    }

    pub fn into_vec(self) -> Vec<ImportDiagnostic> {
        self.items
    }

    pub fn build_report(
        self,
        source_format: String,
        source_version: Option<String>,
        output_dir: String,
        verified: bool,
        mut summary: ImportSummary,
    ) -> ImportReport {
        let mut warning_counts = BTreeMap::new();
        for item in &self.items {
            match item.severity {
                DiagnosticSeverity::Warning => {
                    summary.warnings += 1;
                    *warning_counts.entry(item.code.clone()).or_insert(0) += 1;
                }
                DiagnosticSeverity::Info => {
                    summary.infos += 1;
                }
            }
        }
        ImportReport {
            format_version: 1,
            source_format,
            source_version,
            output_dir,
            verified,
            summary,
            warning_counts,
            diagnostics: self.items,
        }
    }
}
