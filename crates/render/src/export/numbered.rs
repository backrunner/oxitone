//! Publish automatic takes without overwriting an earlier bounce. The encoder
//! sees a private sibling on the same volume. Only complete takes are exposed.
use super::targets::io_err;
use crate::render_wav::{OutputPolicy, RenderOptions, RenderReport, StemMode};
use oxitone_core::OxitoneError;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Exclusive rename works for both files and complete directories.
#[cfg(any(target_vendor = "apple", target_os = "linux", target_os = "android"))]
fn publish(source: &Path, target: &Path) -> io::Result<()> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    renameat_with(CWD, source, CWD, target, RenameFlags::NOREPLACE).map_err(Into::into)
}

#[cfg(not(any(target_vendor = "apple", target_os = "linux", target_os = "android")))]
fn publish(source: &Path, target: &Path) -> io::Result<()> {
    if source.is_file() {
        return fs::hard_link(source, target);
    }
    // Reserve the entire directory before adding any files. Never merge takes.
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        fs::hard_link(entry.path(), target.join(entry.file_name()))?;
    }
    Ok(())
}

fn numbered(path: &Path, stems: bool, take: u32) -> PathBuf {
    if take == 1 {
        return path.to_owned();
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let (stem, suffix) = if stems {
        name.strip_suffix("-stems")
            .map_or((name.as_ref(), ""), |s| (s, "-stems"))
    } else {
        let len = path.file_stem().unwrap_or_default().to_string_lossy().len();
        name.split_at(len)
    };
    path.with_file_name(format!("{stem}-{take}{suffix}"))
}

pub(crate) fn render(
    options: &RenderOptions,
    encode: impl FnOnce(&RenderOptions) -> Result<RenderReport, OxitoneError>,
) -> Result<RenderReport, OxitoneError> {
    let path = &options.path;
    let stems = options.stems != StemMode::None;
    if path.file_name().is_none()
        || (!stems && options.formats.len() > 1)
        || options.formats.iter().any(|target| target.path.is_some())
    {
        return Err(io_err(
            path,
            "Numbered takes require one output file or one stem directory",
        ));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let fail = |e: io::Error| io_err(path, format!("Cannot publish audio: {e}"));
    fs::create_dir_all(parent).map_err(fail)?;
    let temp = tempfile::Builder::new()
        .prefix(".oxitone-render-")
        .tempdir_in(parent)
        .map_err(fail)?;
    let mut staged = options.clone();
    staged.path = temp.path().join(if stems { "stems" } else { "mix" });
    if !stems {
        if let Some(extension) = path.extension() {
            staged.path.set_extension(extension);
        }
    }
    staged.if_exists = OutputPolicy::Replace;
    let mut report = encode(&staged)?;
    for take in 1..=10_000 {
        let target = numbered(path, stems, take);
        match publish(&staged.path, &target) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(fail(err)),
        }
        for file in &mut report.files {
            let published = if stems {
                let name = Path::new(&file.path)
                    .file_name()
                    .ok_or_else(|| io_err(path, "Expected a filename for the rendered stem"))?;
                target.join(name)
            } else {
                target.clone()
            };
            file.path = published.display().to_string();
        }
        if let Ok(directory) = fs::File::open(parent) {
            let _ = directory.sync_all();
        }
        return Ok(report);
    }
    Err(io_err(
        path,
        "Choose an explicit output path for this render",
    ))
}

#[cfg(test)]
#[path = "../../tests/unit/export/numbered.rs"]
mod tests;
