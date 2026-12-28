//! Atomic streaming WAV export sink wrapping `WavWriter`.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use oxitone_core::OxitoneError;

use crate::wav::{WavBitDepth, WavWriter};

use super::atomic::TempOutputFile;

pub struct WavExportSink {
    temp: TempOutputFile,
    writer: WavWriter<BufWriter<File>>,
}

impl WavExportSink {
    pub fn create(
        path: &Path,
        sample_rate: u32,
        depth: WavBitDepth,
        dither_seed: Option<u64>,
        max_block: usize,
    ) -> Result<Self, OxitoneError> {
        let (temp, writer_io) = TempOutputFile::open_writer(path)?;
        let writer =
            WavWriter::from_writer(writer_io, path, sample_rate, depth, dither_seed, max_block)?;
        Ok(Self { temp, writer })
    }

    pub fn write_block(&mut self, left: &[f32], right: &[f32]) -> Result<(), OxitoneError> {
        self.writer.write_block(left, right)
    }

    pub(super) fn pcm_encoding(&self) -> (WavBitDepth, bool) {
        self.writer.pcm_encoding()
    }

    pub fn frames(&self) -> u64 {
        self.writer.frames()
    }

    pub fn finish(self) -> Result<u64, OxitoneError> {
        let frames = self.writer.frames();
        self.writer.into_inner()?;
        self.temp.commit()?;
        Ok(frames)
    }
}
