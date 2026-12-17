//! `oxitone-importers` — Multi-format DAW project importers targeting Oxitone.
//!
//! Architecture:
//! `Source (.flp / .zip / future .dawproject)` -> `ProjectImporter` -> format-agnostic [`ir::ImportedProject`]
//! -> [`mapper::map_project`] -> [`emitter`] (editable TypeScript project and/or portable snapshot)
//! + optional offline `oxitone::Engine::compile` verification (no audio device opened).

pub mod diagnostics;
pub mod emitter;
pub mod flp;
pub mod ir;
pub mod mapper;
pub mod options;
pub mod registry;
pub mod zip_archive;
mod zip_validate;

use std::fs::File;
use std::io::Read;
use std::path::Path;

use oxitone::{CompileOptions, Engine};
use oxitone_core::{codes, OxitoneError};

pub use diagnostics::{
    DiagnosticCollector, DiagnosticSeverity, ImportDiagnostic, ImportReport, ImportSummary,
};
pub use options::{
    ArrangementSelector, ImportOptions, ImportResult, OutputFormat, PluginImportMode,
};
pub use registry::{ImporterDescriptor, ImporterRegistry, ProjectImporter};

/// List all built-in supported import formats.
pub fn supported_formats() -> Vec<ImporterDescriptor> {
    ImporterRegistry::with_builtin().descriptors()
}

/// Auto-detect which built-in importer handles `path` using extension and leading magic bytes.
pub fn detect_format(path: &Path) -> Result<ImporterDescriptor, OxitoneError> {
    let header = read_leading_bytes(path)?;
    let registry = ImporterRegistry::with_builtin();
    let importer = registry.resolve(None, path, &header)?;
    Ok(importer.descriptor())
}

/// Import a source DAW project using the built-in multi-format registry.
pub fn import_project(options: &ImportOptions) -> Result<ImportResult, OxitoneError> {
    let registry = ImporterRegistry::with_builtin();
    import_project_with_registry(options, &registry)
}

/// Import a source DAW project using a caller-supplied [`ImporterRegistry`].
pub fn import_project_with_registry(
    options: &ImportOptions,
    registry: &ImporterRegistry,
) -> Result<ImportResult, OxitoneError> {
    let header = read_leading_bytes(&options.input_path)?;
    let importer = registry.resolve(options.format.as_deref(), &options.input_path, &header)?;

    emitter::fs_atomic::prepare_output_dir(&options.output_dir, options.force)?;

    let mut diagnostics = DiagnosticCollector::new();
    let ir = importer.parse(options, &mut diagnostics)?;
    let mapped = mapper::map_project(&ir, options, &mut diagnostics)?;

    let mut verified = false;
    if options.verify {
        verify_snapshot_offline(&mapped.snapshot, &options.output_dir)?;
        verified = true;
    }

    let report = diagnostics.build_report(
        ir.source_format.clone(),
        ir.source_version.clone(),
        options.output_dir.display().to_string(),
        verified,
        mapped.summary.clone(),
    );
    let artifacts = emitter::emit_all(&mapped, options, &report)?;

    Ok(ImportResult {
        output_dir: options.output_dir.clone(),
        ts_entry: artifacts.ts_entry,
        snapshot_path: artifacts.snapshot_path,
        report_path: artifacts.report_path,
        report,
        snapshot: Some(mapped.snapshot),
    })
}

fn verify_snapshot_offline(
    snapshot: &oxitone_core::wire::ProjectSnapshot,
    asset_base_dir: &Path,
) -> Result<(), OxitoneError> {
    // Offline compile check only: Engine::new never opens an audio output device.
    let mut engine = Engine::new(None)?;
    let compile_opts = CompileOptions {
        asset_base_dir: Some(asset_base_dir.to_path_buf()),
    };
    engine.compile_with_options(snapshot, &compile_opts)?;
    Ok(())
}

fn read_leading_bytes(path: &Path) -> Result<Vec<u8>, OxitoneError> {
    if path.as_os_str().is_empty() || path.to_string_lossy().contains('\0') {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            "input path must be a nonempty local path",
        ));
    }
    let mut file = File::open(path).map_err(|err| {
        OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!("cannot open import source: {err}"),
            path.display().to_string(),
        )
    })?;
    let mut buf = vec![0u8; 4096];
    let n = file.read(&mut buf).map_err(|err| {
        OxitoneError::with_path(
            codes::ASSET_UNAVAILABLE,
            format!("failed to read import source header: {err}"),
            path.display().to_string(),
        )
    })?;
    buf.truncate(n);
    Ok(buf)
}
