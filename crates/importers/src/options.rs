//! Public options and result types for multi-format DAW project imports.

use std::path::PathBuf;

use oxitone_core::wire::ProjectSnapshot;
use serde::{Deserialize, Serialize};

use crate::diagnostics::ImportReport;

/// Target artifact(s) generated in the output directory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputFormat {
    /// Editable Oxitone TypeScript project (`oxitone.json` + `src/*.ts` + `assets/`).
    #[default]
    Ts,
    /// Portable canonical snapshot (`oxitone.project.json` + `assets/`).
    Snapshot,
    /// Emit both editable TypeScript source and `oxitone.project.json`.
    Both,
}

/// Strategy for translating source DAW plugins during import.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginImportMode {
    /// Map DAW stock plugins to Oxitone OXP plugins; resolve third-party VST3 bundles locally
    /// for TypeScript passthrough when installed, falling back to mapped OXP plugins otherwise.
    #[default]
    Auto,
    /// Always map both stock and third-party plugins strictly to portable Oxitone OXP plugins
    /// without probing local OS VST3 folders.
    PortableOxp,
}

/// Arrangement selector for formats supporting multiple arrangements (e.g. FL Studio 20+).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ArrangementSelector {
    Index(usize),
    Name(String),
}

/// Options controlling how a source DAW project is imported.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportOptions {
    /// Explicit importer format ID (`"flp"`). `None` auto-detects from extension and magic bytes.
    #[serde(default)]
    pub format: Option<String>,
    /// Input `.flp` / `.zip` / DAW project path.
    pub input_path: PathBuf,
    /// Destination directory for the imported Oxitone project.
    pub output_dir: PathBuf,
    /// Output format (`ts`, `snapshot`, or `both`).
    #[serde(default)]
    pub output_format: OutputFormat,
    /// Plugin translation mode (`auto` or `portableOxp`).
    #[serde(default)]
    pub plugin_mode: PluginImportMode,
    /// Additional local directories searched when resolving referenced audio samples.
    #[serde(default)]
    pub sample_search_dirs: Vec<PathBuf>,
    /// Additional local directories searched when resolving third-party `.vst3` bundles.
    #[serde(default)]
    pub vst3_search_dirs: Vec<PathBuf>,
    /// Optional arrangement selection when source contains multiple arrangements.
    #[serde(default)]
    pub arrangement: Option<ArrangementSelector>,
    /// Keep unused default mixer inserts instead of pruning them.
    #[serde(default)]
    pub keep_empty_mixer: bool,
    /// Run offline native `oxitone::Engine::compile` verification (no audio device opened).
    #[serde(default = "default_true")]
    pub verify: bool,
    /// Optional custom path for writing `import-report.json`.
    #[serde(default)]
    pub report_path: Option<PathBuf>,
    /// Allow writing into an existing non-empty destination directory.
    #[serde(default)]
    pub force: bool,
}

fn default_true() -> bool {
    true
}

impl ImportOptions {
    pub fn new(input_path: impl Into<PathBuf>, output_dir: impl Into<PathBuf>) -> Self {
        Self {
            format: None,
            input_path: input_path.into(),
            output_dir: output_dir.into(),
            output_format: OutputFormat::Ts,
            plugin_mode: PluginImportMode::Auto,
            sample_search_dirs: Vec::new(),
            vst3_search_dirs: Vec::new(),
            arrangement: None,
            keep_empty_mixer: false,
            verify: true,
            report_path: None,
            force: false,
        }
    }
}

/// Complete outcome returned by [`crate::import_project`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub output_dir: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts_entry: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_path: Option<PathBuf>,
    pub report_path: PathBuf,
    pub report: ImportReport,
    #[serde(skip)]
    pub snapshot: Option<ProjectSnapshot>,
}
