//! Streaming Ogg Vorbis export sink using the sample encoder (native hosts).

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_samples::VorbisWriter;

use super::atomic::{io_err, TempOutputFile};

const DEFAULT_VORBIS_QUALITY: f32 = 0.5;

pub struct OggExportSink {
    temp: TempOutputFile,
    encoder: VorbisWriter<BufWriter<File>>,
    total_frames: u64,
}

impl OggExportSink {
    pub fn create(
        path: &Path,
        sample_rate: u32,
        quality: Option<f64>,
        serial: i32,
    ) -> Result<Self, OxitoneError> {
        let q = quality.unwrap_or(f64::from(DEFAULT_VORBIS_QUALITY));
        if !q.is_finite() || !(-0.2..=1.0).contains(&q) {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                format!("Ogg Vorbis quality must be in -0.2..=1.0, got {q}"),
                "$.quality",
            ));
        }
        let (temp, writer) = TempOutputFile::open_writer(path)?;
        let encoder = VorbisWriter::new(writer, sample_rate, 2, q as f32, serial as u32)
            .map_err(|e| io_err(path, format!("ogg encoder build failed: {e}")))?;
        Ok(Self {
            temp,
            encoder,
            total_frames: 0,
        })
    }

    pub fn write_block(&mut self, left: &[f32], right: &[f32]) -> Result<(), OxitoneError> {
        self.encoder
            .write_planar(&[left, right])
            .map_err(|e| io_err(self.temp.dest_path(), format!("ogg encode failed: {e}")))?;
        self.total_frames += left.len() as u64;
        Ok(())
    }

    pub fn frames(&self) -> u64 {
        self.total_frames
    }

    pub fn finish(self) -> Result<u64, OxitoneError> {
        let writer = self
            .encoder
            .finish()
            .map_err(|e| io_err(self.temp.dest_path(), format!("ogg finish failed: {e}")))?;
        drop(writer);
        self.temp.commit()?;
        Ok(self.total_frames)
    }
}
