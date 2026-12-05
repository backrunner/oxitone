//! Atomic temp-file publishing for offline audio exports.

use std::fs::{File, OpenOptions};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use oxitone_core::error::{codes, OxitoneError};

static NEXT_TMP: AtomicU64 = AtomicU64::new(0);

/// Temp output path alongside the destination; deleted on drop unless committed.
pub struct TempOutputFile {
    dest: PathBuf,
    temp: PathBuf,
    committed: bool,
}

impl TempOutputFile {
    pub fn prepare(dest: &Path) -> Result<Self, OxitoneError> {
        let dest = if dest.is_absolute() {
            dest.to_path_buf()
        } else {
            std::env::current_dir()
                .map_err(|e| io_err(dest, format!("failed to resolve current directory: {e}")))?
                .join(dest)
        };
        let parent = dest
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| io_err(&dest, "output path must include a parent directory"))?;
        let name = dest
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .ok_or_else(|| io_err(&dest, "output path must name a file"))?;
        std::fs::create_dir_all(parent)
            .map_err(|e| io_err(&dest, format!("cannot create output directory: {e}")))?;
        let seq = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
        let temp = parent.join(format!(".{name}.oxitone-{}-{seq}.tmp", std::process::id()));
        Ok(Self {
            dest,
            temp,
            committed: false,
        })
    }

    pub fn open_writer(dest: &Path) -> Result<(Self, BufWriter<File>), OxitoneError> {
        let temp_file = Self::prepare(dest)?;
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_file.temp)
            .map_err(|e| {
                io_err(
                    &temp_file.dest,
                    format!("failed to create output file: {e}"),
                )
            })?;
        Ok((temp_file, BufWriter::new(file)))
    }

    pub fn temp_path(&self) -> &Path {
        &self.temp
    }

    pub fn dest_path(&self) -> &Path {
        &self.dest
    }

    pub fn commit(mut self) -> Result<(), OxitoneError> {
        if let Ok(file) = File::open(&self.temp) {
            let _ = file.sync_all();
        }
        std::fs::rename(&self.temp, &self.dest)
            .map_err(|e| io_err(&self.dest, format!("failed to publish output file: {e}")))?;
        self.committed = true;
        if let Some(parent) = self.dest.parent() {
            if let Ok(dir) = File::open(parent) {
                let _ = dir.sync_all();
            }
        }
        Ok(())
    }
}

impl Drop for TempOutputFile {
    fn drop(&mut self) {
        if !self.committed {
            let _ = std::fs::remove_file(&self.temp);
        }
    }
}

pub(super) fn io_err(path: &Path, message: impl Into<String>) -> OxitoneError {
    OxitoneError::with_path(
        codes::INVALID_PROJECT,
        message.into(),
        path.display().to_string(),
    )
}
