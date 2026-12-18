//! A capture must come from this session and decode completely before replacing a review image.
use std::{
    fs::{self, File},
    io::{self, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

const END: &[u8; 12] = b"\0\0\0\0IEND\xae\x42\x60\x82";

pub(super) struct WindowImage {
    _directory: tempfile::TempDir,
    pub path: PathBuf,
    destination: PathBuf,
}

impl WindowImage {
    pub fn new(destination: &Path) -> io::Result<Self> {
        let destination = std::path::absolute(destination)?;
        let parent = destination
            .parent()
            .ok_or_else(|| io::Error::other("Expected a file path"))?;
        let directory = tempfile::Builder::new()
            .prefix(".oxitone-shot-")
            .tempdir_in(parent)?;
        Ok(Self {
            path: directory.path().join("window.png"),
            _directory: directory,
            destination,
        })
    }

    /// Some WindowServer helpers remain alive after closing the PNG. Only consider a
    /// finished PNG for early cleanup. The full decoder still has the final say.
    pub fn written(&self) -> bool {
        let Ok(mut file) = File::open(&self.path) else {
            return false;
        };
        let mut end = [0; 12];
        file.seek(SeekFrom::End(-12)).is_ok() && file.read_exact(&mut end).is_ok() && &end == END
    }

    pub fn publish(self) -> io::Result<()> {
        if !self.written() {
            return Err(io::Error::other("Incomplete window PNG"));
        }
        let decoder = png::Decoder::new(BufReader::new(File::open(&self.path)?));
        let mut reader = decoder.read_info().map_err(io::Error::other)?;
        while reader.next_row().map_err(io::Error::other)?.is_some() {}
        reader.finish().map_err(io::Error::other)?;
        fs::rename(&self.path, self.destination)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/capture/window_image.rs"]
mod tests;
