//! Streaming FLAC export sink backed by `flacenc` (16-bit and 24-bit int).

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

use flacenc::bitsink::ByteSink;
use flacenc::component::{BitRepr, Frame, FrameOffset, Stream};
use flacenc::config::Encoder as FlacConfig;
use flacenc::constant::qlpc::DEFAULT_PRECISION;
use flacenc::encode_fixed_size_frame;
use flacenc::error::Verify;
use flacenc::source::{Context, Fill, FrameBuf};
use oxitone_core::error::{codes, OxitoneError};
use oxitone_dsp::dither::TpdfDither;

use super::atomic::{io_err, TempOutputFile};

const FLAC_BLOCK_SIZE: usize = 4096;

pub struct FlacExportSink {
    temp: TempOutputFile,
    file: BufWriter<File>,
    config: flacenc::error::Verified<FlacConfig>,
    stream: Stream,
    frame_buf: FrameBuf,
    context: Context,
    bit_sink: ByteSink,
    pending: Vec<i32>,
    bits_per_sample: usize,
    dither: Option<TpdfDither>,
    frame_number: usize,
    encoded_frames: u64,
    total_frames: u64,
}

fn encoder_config(level: u8) -> FlacConfig {
    let mut cfg = FlacConfig::default();
    cfg.block_size = FLAC_BLOCK_SIZE;
    cfg.multithread = false;
    match level.min(8) {
        0 => {
            cfg.stereo_coding.use_midside = false;
            cfg.stereo_coding.use_leftside = false;
            cfg.stereo_coding.use_rightside = false;
            cfg.subframe_coding.use_lpc = false;
            cfg.subframe_coding.fixed.max_order = 2;
        }
        1..=2 => {
            cfg.stereo_coding.use_leftside = false;
            cfg.stereo_coding.use_rightside = false;
            cfg.subframe_coding.use_lpc = false;
            cfg.subframe_coding.fixed.max_order = 4;
        }
        3..=5 => {
            cfg.subframe_coding.qlpc.lpc_order = 8;
            cfg.subframe_coding.qlpc.quant_precision = DEFAULT_PRECISION;
        }
        _ => {
            cfg.subframe_coding.qlpc.lpc_order = 12;
            cfg.subframe_coding.qlpc.quant_precision = DEFAULT_PRECISION;
        }
    }
    cfg
}

impl FlacExportSink {
    pub fn create(
        path: &Path,
        sample_rate: u32,
        bits_per_sample: u8,
        compression_level: u8,
        dither_seed: Option<u64>,
    ) -> Result<Self, OxitoneError> {
        if bits_per_sample != 16 && bits_per_sample != 24 {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                format!("FLAC export supports 16 or 24 bitDepth, got {bits_per_sample}"),
                "$.bitDepth",
            ));
        }
        let config = encoder_config(compression_level)
            .into_verified()
            .map_err(|(_, e)| io_err(path, format!("invalid FLAC config: {e}")))?;
        let mut stream = Stream::new(sample_rate as usize, 2, bits_per_sample as usize)
            .map_err(|e| io_err(path, format!("invalid FLAC stream info: {e}")))?;
        stream
            .stream_info_mut()
            .set_block_sizes(FLAC_BLOCK_SIZE, FLAC_BLOCK_SIZE)
            .map_err(|e| io_err(path, format!("invalid FLAC block size: {e}")))?;
        let frame_buf = FrameBuf::with_size(2, FLAC_BLOCK_SIZE)
            .map_err(|e| io_err(path, format!("FLAC buffer error: {e}")))?;
        let context = Context::new(bits_per_sample as usize, 2);

        let (temp, mut file) = TempOutputFile::open_writer(path)?;
        let mut bit_sink = ByteSink::new();
        stream
            .write(&mut bit_sink)
            .map_err(|e| io_err(path, format!("failed to write FLAC header: {e:?}")))?;
        file.write_all(bit_sink.as_slice())
            .map_err(|e| io_err(path, format!("failed to write FLAC header: {e}")))?;
        bit_sink.clear();

        Ok(Self {
            temp,
            file,
            config,
            stream,
            frame_buf,
            context,
            bit_sink,
            pending: Vec::with_capacity(FLAC_BLOCK_SIZE * 2),
            bits_per_sample: bits_per_sample as usize,
            dither: dither_seed.map(TpdfDither::new),
            frame_number: 0,
            encoded_frames: 0,
            total_frames: 0,
        })
    }

    fn quantize(&mut self, sample: f32) -> i32 {
        match (self.bits_per_sample, &mut self.dither) {
            (16, Some(d)) => i32::from(d.quantize_i16(sample)),
            (16, None) => (f64::from(sample) * 32_768.0)
                .round()
                .clamp(-32_768.0, 32_767.0) as i32,
            (_, Some(d)) => d.quantize_i24(sample),
            (_, None) => (f64::from(sample) * 8_388_608.0)
                .round()
                .clamp(-8_388_608.0, 8_388_607.0) as i32,
        }
    }

    fn flush_chunk(&mut self, interleaved_len: usize) -> Result<(), OxitoneError> {
        let dest = self.temp.dest_path().to_path_buf();
        let slice = &self.pending[..interleaved_len];
        (&mut self.frame_buf, &mut self.context)
            .fill_interleaved(slice)
            .map_err(|e| io_err(&dest, format!("FLAC frame fill failed: {e}")))?;
        let raw = encode_fixed_size_frame(
            &self.config,
            &self.frame_buf,
            self.frame_number,
            self.stream.stream_info(),
        )
        .map_err(|e| io_err(&dest, format!("FLAC encode failed: {e}")))?;
        let (mut header, subframes) = raw.into_parts();
        header.set_frame_offset(FrameOffset::StartSample(self.encoded_frames));
        let frame = Frame::new(header, subframes.into_iter())
            .map_err(|e| io_err(&dest, format!("FLAC frame rebuild failed: {e}")))?;
        self.stream.stream_info_mut().update_frame_info(&frame);
        self.bit_sink.clear();
        frame
            .write(&mut self.bit_sink)
            .map_err(|e| io_err(&dest, format!("FLAC serialization failed: {e:?}")))?;
        self.file
            .write_all(self.bit_sink.as_slice())
            .map_err(|e| io_err(&dest, format!("FLAC write failed: {e}")))?;
        self.pending.drain(..interleaved_len);
        self.frame_number += 1;
        self.encoded_frames += (interleaved_len / 2) as u64;
        Ok(())
    }

    pub fn write_block(&mut self, left: &[f32], right: &[f32]) -> Result<(), OxitoneError> {
        debug_assert_eq!(left.len(), right.len());
        for (&l, &r) in left.iter().zip(right.iter()) {
            let ql = self.quantize(l);
            let qr = self.quantize(r);
            self.pending.push(ql);
            self.pending.push(qr);
            if self.pending.len() >= FLAC_BLOCK_SIZE * 2 {
                self.flush_chunk(FLAC_BLOCK_SIZE * 2)?;
            }
        }
        self.total_frames += left.len() as u64;
        Ok(())
    }

    pub fn frames(&self) -> u64 {
        self.total_frames
    }

    pub fn finish(mut self) -> Result<u64, OxitoneError> {
        if !self.pending.is_empty() {
            let rem = self.pending.len();
            self.flush_chunk(rem)?;
        }
        let dest = self.temp.dest_path().to_path_buf();
        let md5 = self.context.md5_digest();
        let total = self.context.total_samples();
        self.stream.stream_info_mut().set_md5_digest(&md5);
        self.stream.stream_info_mut().set_total_samples(total);
        self.bit_sink.clear();
        self.stream
            .write(&mut self.bit_sink)
            .map_err(|e| io_err(&dest, format!("failed to finalize FLAC header: {e:?}")))?;
        self.file
            .flush()
            .map_err(|e| io_err(&dest, format!("FLAC flush failed: {e}")))?;
        self.file
            .seek(SeekFrom::Start(0))
            .map_err(|e| io_err(&dest, format!("FLAC seek failed: {e}")))?;
        self.file
            .write_all(self.bit_sink.as_slice())
            .map_err(|e| io_err(&dest, format!("FLAC header patch failed: {e}")))?;
        self.file
            .flush()
            .map_err(|e| io_err(&dest, format!("FLAC flush failed: {e}")))?;
        drop(self.file);
        let frames = self.total_frames;
        self.temp.commit()?;
        Ok(frames)
    }
}
