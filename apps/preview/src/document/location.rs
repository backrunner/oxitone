//! Finder and Save a Copy should point at the document the author opened.
use super::wire::DocumentView;
use std::path::Path;

impl DocumentView {
    pub(crate) fn durable_location(&self) -> &Path {
        if let Some(archive) = self.archive_path.as_deref() {
            return Path::new(archive);
        }
        let folder = Path::new(&self.project_root);
        let manifest = folder.join("oxitone.json");
        if self
            .files
            .iter()
            .any(|file| Path::new(&file.path) == manifest)
        {
            return folder;
        }
        self.entry.as_deref().map(Path::new).unwrap_or(folder)
    }

    pub(crate) fn copy_destination(&self) -> Option<(&Path, String)> {
        let location = self.durable_location();
        let directory = location.parent()?;
        let title = if location == Path::new(&self.project_root) {
            location.file_name()
        } else {
            location.file_stem()
        };
        let name = title.and_then(|s| s.to_str()).unwrap_or("Song");
        let suffix = if self.archive_path.is_some() {
            " Copy.oxi"
        } else {
            ".oxi"
        };
        Some((directory, format!("{name}{suffix}")))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/document/location.rs"]
mod tests;
