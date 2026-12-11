//! Native Rust `oxitone export-midi <snapshot|project-dir> <output.mid>` command.

use std::path::Path;

use oxitone::{Engine, MidiExportOptions};
use oxitone_core::{codes, OxitoneError};
use serde_json::json;

use super::render::load_project_input;

pub fn run(input: &Path, output: &Path) -> Result<(), OxitoneError> {
    let loaded = load_project_input(input)?;
    let engine = Engine::new(None)?;
    let opts = MidiExportOptions {
        path: Some(output.display().to_string()),
        ..MidiExportOptions::default()
    };
    let result = engine
        .export_midi(&loaded.snapshot, &opts)
        .map_err(|err| err.error)?;
    let report = json!({
        "path": output.display().to_string(),
        "bytes": result.bytes.len(),
        "diagnostics": result.diagnostics,
    });
    let text = serde_json::to_string_pretty(&report).map_err(|err| {
        OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("failed to serialize MIDI report: {err}"),
        )
    })?;
    println!("{text}");
    Ok(())
}
