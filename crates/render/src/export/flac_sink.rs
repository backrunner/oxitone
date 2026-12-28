//! Streaming stereo FLAC. The render clock and frame count are carried
//! through unchanged, including at 176.4, 192, 352.8 and 384 kHz.

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::BitDepth;
use oxitone_dsp::dither::{quantize_i16, quantize_i24, TpdfDither};
use rusty_flac::{EncodedFrame, Encoder};

use super::atomic::{io_err, TempOutputFile};

const BLOCK_FRAMES: usize = 4096;
const MAX_FRAMES: u64 = (1 << 36) - 1;

/// RFC 9639 §9.1.2. Outside these ranges, only STREAMINFO can carry the
/// exact rate. The dedicated codes and whole-kHz form are covered here too.
pub fn flac_rate_fits_frame_header(rate: u32) -> bool {
    rate != 0 && (rate <= 65_535 || (rate.is_multiple_of(10) && rate <= 655_350))
}

pub struct FlacExportSink {
    temp: TempOutputFile,
    file: BufWriter<File>,
    encoder: Box<Encoder>,
    pending: Vec<i32>,
    bits: u8,
    dither: Option<TpdfDither>,
    total_frames: u64,
}

fn write_frames(
    file: &mut BufWriter<File>,
    path: &Path,
    frames: Vec<EncodedFrame>,
) -> Result<(), OxitoneError> {
    for frame in frames {
        file.write_all(&frame.data)
            .map_err(|e| io_err(path, e.to_string()))?;
    }
    Ok(())
}

impl FlacExportSink {
    pub fn create(
        path: &Path,
        sample_rate: u32,
        bits: u8,
        compression_level: u8,
        dither_seed: Option<u64>,
    ) -> Result<Self, OxitoneError> {
        if !matches!(bits, 16 | 24) {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                format!("FLAC export supports 16 or 24 bitDepth, got {bits}"),
                "$.bitDepth",
            ));
        }
        if compression_level > 8 {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                "FLAC compressionLevel must be between 0 and 8",
                "$.compressionLevel",
            ));
        }
        let mut encoder = Box::new(Encoder::new(sample_rate, 2, u32::from(bits)).map_err(|e| {
            OxitoneError::with_path(codes::INVALID_PROJECT, e.to_string(), "$.sampleRate")
        })?);
        encoder.set_compression_level(u32::from(compression_level));
        encoder
            .set_block_size(BLOCK_FRAMES as u32)
            .map_err(|e| io_err(path, e.to_string()))?;
        let (temp, mut file) = TempOutputFile::open_writer(path)?;
        file.write_all(&encoder.stream_info_placeholder().stream_header())
            .map_err(|e| io_err(path, e.to_string()))?;
        Ok(Self {
            temp,
            file,
            encoder,
            pending: Vec::with_capacity(BLOCK_FRAMES * 2),
            bits,
            dither: dither_seed.map(TpdfDither::new),
            total_frames: 0,
        })
    }

    fn push_pending(&mut self) -> Result<(), OxitoneError> {
        self.encoder
            .push_interleaved(&self.pending)
            .map_err(|e| io_err(self.temp.dest_path(), e.to_string()))?;
        self.pending.clear();
        Ok(())
    }

    pub fn write_block(&mut self, left: &[f32], right: &[f32]) -> Result<(), OxitoneError> {
        if left.len() != right.len() || left.iter().chain(right).any(|x| !x.is_finite()) {
            return Err(io_err(
                self.temp.dest_path(),
                "expected equal-length finite PCM planes",
            ));
        }
        if left.len() as u64 > MAX_FRAMES - self.total_frames {
            return Err(io_err(
                self.temp.dest_path(),
                "FLAC exceeds the 36-bit frame count",
            ));
        }
        for (&l, &r) in left.iter().zip(right) {
            for value in [l, r] {
                self.pending.push(if self.bits == 16 {
                    i32::from(quantize_i16(value, self.dither.as_mut()))
                } else {
                    quantize_i24(value, self.dither.as_mut())
                });
            }
            if self.pending.len() == BLOCK_FRAMES * 2 {
                self.push_pending()?;
                write_frames(
                    &mut self.file,
                    self.temp.dest_path(),
                    self.encoder.take_frames(),
                )?;
            }
        }
        self.total_frames += left.len() as u64;
        Ok(())
    }

    pub(super) fn streamable_subset(&self) -> bool {
        self.encoder.is_subset()
    }

    pub(super) fn pcm_encoding(&self) -> (BitDepth, bool) {
        let depth = if self.bits == 16 {
            BitDepth::Pcm16
        } else {
            BitDepth::Pcm24
        };
        (depth, self.dither.is_some())
    }

    pub fn frames(&self) -> u64 {
        self.total_frames
    }

    pub fn finish(mut self) -> Result<u64, OxitoneError> {
        if !self.pending.is_empty() {
            self.push_pending()?;
        }
        let path = self.temp.dest_path();
        let (frames, info) = self.encoder.finish_frames();
        if info.total_samples != self.total_frames {
            return Err(io_err(path, "FLAC encoder changed the PCM frame count"));
        }
        write_frames(&mut self.file, path, frames)?;
        // Seeking the buffered writer flushes the encoded data. Only publish
        // after patching STREAMINFO with the final length, frame sizes and MD5.
        self.file
            .seek(SeekFrom::Start(0))
            .map_err(|e| io_err(path, e.to_string()))?;
        self.file
            .write_all(&info.stream_header())
            .map_err(|e| io_err(path, e.to_string()))?;
        self.file.flush().map_err(|e| io_err(path, e.to_string()))?;
        drop(self.file);
        self.temp.commit()?;
        Ok(self.total_frames)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/export/flac_sink.rs"]
mod tests;
