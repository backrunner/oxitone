//! Extensible multi-format importer registry (`flp`, future `dawproject`, `als`, etc.).

use std::path::Path;

use oxitone_core::{codes, OxitoneError};

use crate::diagnostics::DiagnosticCollector;
use crate::flp::FlpImporter;
use crate::ir::ImportedProject;
use crate::options::ImportOptions;

/// Metadata describing a registered source DAW format importer.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImporterDescriptor {
    pub format_id: &'static str,
    pub display_name: &'static str,
    pub extensions: &'static [&'static str],
}

/// Trait implemented by every source format importer.
pub trait ProjectImporter: Send + Sync {
    fn descriptor(&self) -> ImporterDescriptor;

    /// Inspect path extension and optional leading header bytes (`<= 4096` bytes).
    fn can_import(&self, path: &Path, header: &[u8]) -> bool;

    /// Parse the source file into the format-agnostic Oxitone import IR.
    fn parse(
        &self,
        options: &ImportOptions,
        diagnostics: &mut DiagnosticCollector,
    ) -> Result<ImportedProject, OxitoneError>;
}

/// Registry of available project importers, supporting explicit format selection or auto-detection.
pub struct ImporterRegistry {
    importers: Vec<Box<dyn ProjectImporter>>,
}

impl Default for ImporterRegistry {
    fn default() -> Self {
        Self::with_builtin()
    }
}

impl ImporterRegistry {
    pub fn empty() -> Self {
        Self {
            importers: Vec::new(),
        }
    }

    pub fn with_builtin() -> Self {
        let mut registry = Self::empty();
        registry.register(Box::new(FlpImporter));
        registry
    }

    pub fn register(&mut self, importer: Box<dyn ProjectImporter>) {
        self.importers.push(importer);
    }

    pub fn descriptors(&self) -> Vec<ImporterDescriptor> {
        self.importers.iter().map(|imp| imp.descriptor()).collect()
    }

    pub fn find_by_id(&self, format_id: &str) -> Option<&dyn ProjectImporter> {
        self.importers
            .iter()
            .find(|imp| imp.descriptor().format_id.eq_ignore_ascii_case(format_id))
            .map(|imp| imp.as_ref())
    }

    pub fn resolve(
        &self,
        format_override: Option<&str>,
        path: &Path,
        header: &[u8],
    ) -> Result<&dyn ProjectImporter, OxitoneError> {
        if let Some(id) = format_override {
            return self.find_by_id(id).ok_or_else(|| {
                let supported = self
                    .importers
                    .iter()
                    .map(|imp| imp.descriptor().format_id)
                    .collect::<Vec<_>>()
                    .join(", ");
                OxitoneError::new(
                    codes::INVALID_PROJECT,
                    format!("unsupported import format {id:?}; supported formats: {supported}"),
                )
            });
        }
        self.importers
            .iter()
            .find(|imp| imp.can_import(path, header))
            .map(|imp| imp.as_ref())
            .ok_or_else(|| {
                OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    "unable to detect a supported DAW project format for input",
                    path.display().to_string(),
                )
            })
    }
}
