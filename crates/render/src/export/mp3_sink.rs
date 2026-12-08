//! Streaming MP3 export sink backed by `mp3lame-encoder` (native hosts).

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::num::NonZeroU32;
use std::path::Path;

use mp3lame_encoder::{Bitrate, Builder, DualPcm, Encoder, FlushGap, Mode, Quality, VbrMode};
use oxitone_core::error::{codes, OxitoneError};

use super::atomic::{io_err, TempOutputFile};

const DEFAULT_MP3_BITRATE_KBPS: u32 = 192;

const BITRATES: &[(u32, Bitrate)] = &[
    (8, Bitrate::Kbps8),
    (16, Bitrate::Kbps16),
    (24, Bitrate::Kbps24),
    (32, Bitrate::Kbps32),
    (40, Bitrate::Kbps40),
    (48, Bitrate::Kbps48),
    (64, Bitrate::Kbps64),
    (80, Bitrate::Kbps80),
    (96, Bitrate::Kbps96),
    (112, Bitrate::Kbps112),
    (128, Bitrate::Kbps128),
    (160, Bitrate::Kbps160),
    (192, Bitrate::Kbps192),
    (224, Bitrate::Kbps224),
    (256, Bitrate::Kbps256),
    (320, Bitrate::Kbps320),
];

fn nearest_bitrate(kbps: u32, sample_rate: u32) -> Bitrate {
    let (min_kbps, max_kbps) = if sample_rate >= 32_000 {
        (32, 320)
    } else if sample_rate >= 16_000 {
        (8, 160)
    } else {
        (8, 64)
    };
    let clamped = kbps.clamp(min_kbps, max_kbps);
    BITRATES
        .iter()
        .filter(|&&(v, _)| v >= min_kbps && v <= max_kbps)
        .min_by_key(|&&(v, _)| v.abs_diff(clamped))
        .map(|&(_, b)| b)
        .unwrap_or(Bitrate::Kbps192)
}

fn quality_from_index(q: u8) -> Quality {
    match q {
        0 => Quality::Best,
        1 => Quality::SecondBest,
        2 => Quality::NearBest,
        3 => Quality::VeryNice,
        4 => Quality::Nice,
        5 => Quality::Good,
        6 => Quality::Decent,
        7 => Quality::Ok,
        8 => Quality::SecondWorst,
        _ => Quality::Worst,
    }
}

pub struct Mp3ExportSink {
    temp: TempOutputFile,
    file: BufWriter<File>,
    encoder: Encoder,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    out_buf: Vec<u8>,
    total_frames: u64,
}

impl Mp3ExportSink {
    pub fn create(
        path: &Path,
        sample_rate: u32,
        bitrate_kbps: Option<u32>,
        quality: Option<f64>,
    ) -> Result<Self, OxitoneError> {
        let mut builder = Builder::new()
            .ok_or_else(|| io_err(path, "failed to create LAME encoder builder"))?
            .with_num_channels(2)
            .map_err(|e| io_err(path, format!("mp3 channels error: {e}")))?
            .with_sample_rate(sample_rate)
            .map_err(|e| io_err(path, format!("mp3 sample rate error: {e}")))?
            .with_output_sample_rate(NonZeroU32::new(sample_rate))
            .map_err(|e| io_err(path, format!("mp3 output rate error: {e}")))?
            .with_mode(Mode::JointStereo)
            .map_err(|e| io_err(path, format!("mp3 mode error: {e}")))?
            .with_quality(Quality::Best)
            .map_err(|e| io_err(path, format!("mp3 quality error: {e}")))?
            .with_to_write_vbr_tag(true)
            .map_err(|e| io_err(path, format!("mp3 tag config error: {e}")))?;

        if let Some(q) = quality {
            if !q.is_finite() || !(0.0..=9.0).contains(&q) {
                return Err(OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    format!("MP3 VBR quality must be in 0..=9, got {q}"),
                    "$.quality",
                ));
            }
            builder = builder
                .with_vbr_mode(VbrMode::Mtrh)
                .map_err(|e| io_err(path, format!("mp3 vbr mode error: {e}")))?
                .with_vbr_quality(quality_from_index(q.round() as u8))
                .map_err(|e| io_err(path, format!("mp3 vbr quality error: {e}")))?;
        } else {
            let brate = nearest_bitrate(
                bitrate_kbps.unwrap_or(DEFAULT_MP3_BITRATE_KBPS),
                sample_rate,
            );
            builder = builder
                .with_vbr_mode(VbrMode::Off)
                .map_err(|e| io_err(path, format!("mp3 cbr mode error: {e}")))?
                .with_brate(brate)
                .map_err(|e| io_err(path, format!("mp3 bitrate error: {e}")))?;
        }

        let encoder = builder
            .build()
            .map_err(|e| io_err(path, format!("mp3 encoder init failed: {e}")))?;
        let (temp, file) = TempOutputFile::open_writer(path)?;
        Ok(Self {
            temp,
            file,
            encoder,
            in_l: Vec::new(),
            in_r: Vec::new(),
            out_buf: Vec::with_capacity(mp3lame_encoder::max_required_buffer_size(4096)),
            total_frames: 0,
        })
    }

    pub fn write_block(&mut self, left: &[f32], right: &[f32]) -> Result<(), OxitoneError> {
        debug_assert_eq!(left.len(), right.len());
        if left.is_empty() {
            return Ok(());
        }
        self.in_l.clear();
        self.in_r.clear();
        self.in_l.extend(left.iter().map(|&v| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        }));
        self.in_r.extend(right.iter().map(|&v| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        }));
        let req = mp3lame_encoder::max_required_buffer_size(self.in_l.len());
        if self.out_buf.capacity() < req {
            self.out_buf.reserve(req - self.out_buf.capacity());
        }
        self.out_buf.clear();
        let written = self
            .encoder
            .encode(
                DualPcm {
                    left: &self.in_l,
                    right: &self.in_r,
                },
                self.out_buf.spare_capacity_mut(),
            )
            .map_err(|e| io_err(self.temp.dest_path(), format!("mp3 encode failed: {e}")))?;
        unsafe { self.out_buf.set_len(written) };
        self.file
            .write_all(&self.out_buf)
            .map_err(|e| io_err(self.temp.dest_path(), format!("mp3 write failed: {e}")))?;
        self.total_frames += left.len() as u64;
        Ok(())
    }

    pub fn frames(&self) -> u64 {
        self.total_frames
    }

    pub fn finish(mut self) -> Result<u64, OxitoneError> {
        let req = mp3lame_encoder::max_required_buffer_size(0);
        if self.out_buf.capacity() < req {
            self.out_buf.reserve(req - self.out_buf.capacity());
        }
        self.out_buf.clear();
        let flushed = self
            .encoder
            .flush::<FlushGap>(self.out_buf.spare_capacity_mut())
            .map_err(|e| io_err(self.temp.dest_path(), format!("mp3 flush failed: {e}")))?;
        unsafe { self.out_buf.set_len(flushed) };
        self.file
            .write_all(&self.out_buf)
            .map_err(|e| io_err(self.temp.dest_path(), format!("mp3 write failed: {e}")))?;
        self.file
            .flush()
            .map_err(|e| io_err(self.temp.dest_path(), format!("mp3 file flush failed: {e}")))?;
        let tag_size = self.encoder.lame_tag_size();
        if tag_size > 0 {
            let mut tag = Vec::with_capacity(tag_size);
            if self.encoder.lame_tag_encode_to_vec(&mut tag).is_some() {
                self.file.seek(SeekFrom::Start(0)).map_err(|e| {
                    io_err(self.temp.dest_path(), format!("mp3 tag seek failed: {e}"))
                })?;
                self.file.write_all(&tag).map_err(|e| {
                    io_err(self.temp.dest_path(), format!("mp3 tag write failed: {e}"))
                })?;
                self.file.flush().map_err(|e| {
                    io_err(self.temp.dest_path(), format!("mp3 tag flush failed: {e}"))
                })?;
            }
        }
        drop(self.file);
        let frames = self.total_frames;
        self.temp.commit()?;
        Ok(frames)
    }
}
