//! Streaming Ogg Vorbis export sink backed by `vorbis_rs` (native hosts).

use std::fs::File;
use std::io::BufWriter;
use std::num::{NonZeroU32, NonZeroU8};
use std::path::Path;

use oxitone_core::error::{codes, OxitoneError};
use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoder, VorbisEncoderBuilder};

use super::atomic::{io_err, TempOutputFile};

const VORBIS_CHUNK: usize = 1024;
const DEFAULT_VORBIS_QUALITY: f32 = 0.5;

pub struct OggExportSink {
    temp: Option<TempOutputFile>,
    encoder: Option<VorbisEncoder<BufWriter<File>>>,
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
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
        let rate_nz =
            NonZeroU32::new(sample_rate).ok_or_else(|| io_err(path, "sample rate must be > 0"))?;
        let chans_nz = NonZeroU8::new(2).unwrap();
        let (temp, writer) = TempOutputFile::open_writer(path)?;
        let encoder = VorbisEncoderBuilder::new_with_serial(rate_nz, chans_nz, writer, serial)
            .bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
                target_quality: q as f32,
            })
            .build()
            .map_err(|e| io_err(path, format!("ogg encoder build failed: {e}")))?;

        Ok(Self {
            temp: Some(temp),
            encoder: Some(encoder),
            buf_l: Vec::with_capacity(VORBIS_CHUNK),
            buf_r: Vec::with_capacity(VORBIS_CHUNK),
            total_frames: 0,
        })
    }

    fn flush_chunk(&mut self) -> Result<(), OxitoneError> {
        if self.buf_l.is_empty() {
            return Ok(());
        }
        let dest = self
            .temp
            .as_ref()
            .expect("temp present")
            .dest_path()
            .to_path_buf();
        let enc = self.encoder.as_mut().expect("encoder present");
        let block: [&[f32]; 2] = [&self.buf_l, &self.buf_r];
        enc.encode_audio_block(block)
            .map_err(|e| io_err(&dest, format!("ogg encode failed: {e}")))?;
        self.buf_l.clear();
        self.buf_r.clear();
        Ok(())
    }

    pub fn write_block(&mut self, left: &[f32], right: &[f32]) -> Result<(), OxitoneError> {
        debug_assert_eq!(left.len(), right.len());
        for (&l, &r) in left.iter().zip(right.iter()) {
            self.buf_l.push(if l.is_finite() {
                l.clamp(-1.0, 1.0)
            } else {
                0.0
            });
            self.buf_r.push(if r.is_finite() {
                r.clamp(-1.0, 1.0)
            } else {
                0.0
            });
            if self.buf_l.len() >= VORBIS_CHUNK {
                self.flush_chunk()?;
            }
        }
        self.total_frames += left.len() as u64;
        Ok(())
    }

    pub fn frames(&self) -> u64 {
        self.total_frames
    }

    pub fn finish(mut self) -> Result<u64, OxitoneError> {
        self.flush_chunk()?;
        let temp = self.temp.take().expect("temp present");
        let dest = temp.dest_path().to_path_buf();
        let encoder = self.encoder.take().expect("encoder present");
        let writer = encoder
            .finish()
            .map_err(|e| io_err(&dest, format!("ogg finish failed: {e}")))?;
        drop(writer);
        let frames = self.total_frames;
        temp.commit()?;
        Ok(frames)
    }
}
