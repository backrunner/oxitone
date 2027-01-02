//! Feed one compiled graph into every requested file.

use std::path::PathBuf;

use oxitone_core::pcg32::{hash64, Hash64Part};
use oxitone_core::wire::AudioExportFormat;
use oxitone_core::OxitoneError;

use crate::export::targets::ResolvedTarget;
use crate::export::{resolve_target_sample_rate, ExportSink, RateAdapter, SinkConfig};
use crate::graph::RenderGraph;
use crate::loudness::FileMeter;
use crate::render_wav::{RenderFileReport, RenderOptions};
use crate::wav::{check_wav_size, export_dither_seed};

/// One file to write. Without buses it receives the graph output.
pub(crate) struct FileSpec<'a> {
    pub stem: Option<String>,
    pub buses: Vec<String>,
    pub path: PathBuf,
    pub target: &'a ResolvedTarget,
}

/// The part of the performance to write, in graph frames.
pub(crate) struct Window {
    pub start: u64,
    pub frames: u64,
    /// Output frames dropped before the first written one, to remove a known delay.
    pub skip: u64,
}

struct Output {
    stem: Option<String>,
    buses: Vec<String>,
    path: PathBuf,
    format: AudioExportFormat,
    sample_rate: u32,
    adapter: RateAdapter,
    sink: ExportSink,
    meter: FileMeter,
    sum_l: Vec<f32>,
    sum_r: Vec<f32>,
}

fn create(
    specs: Vec<FileSpec>,
    frames: u64,
    sample_rate: u32,
    block: usize,
    options: &RenderOptions,
    seed: u64,
    dither_base: u64,
) -> Result<Vec<Output>, OxitoneError> {
    let quality = options.resample_quality.unwrap_or_default();
    let mut outputs = Vec::with_capacity(specs.len());
    for (index, spec) in specs.into_iter().enumerate() {
        let target = spec.target;
        let out_rate = resolve_target_sample_rate(target.format, sample_rate);
        if target.format == AudioExportFormat::Wav {
            debug_assert_eq!(out_rate, sample_rate);
            check_wav_size(frames, 2, target.bit_depth)?;
        }
        let meter_block =
            ((block as f64 * f64::from(out_rate) / f64::from(sample_rate)).ceil() as usize + 64)
                .max(block);
        let serial = hash64(&[
            Hash64Part::Int(seed),
            Hash64Part::Str("oxitone.render.ogg".into()),
            Hash64Part::Int(index as u64),
        ]) as i32;
        let sink = ExportSink::create(
            &spec.path,
            &SinkConfig {
                format: target.format,
                sample_rate: out_rate,
                wav_depth: target.bit_depth,
                compression_level: target.compression_level,
                bitrate_kbps: target.bitrate_kbps,
                quality: target.quality,
                dither_seed: export_dither_seed(dither_base, target.dither, index as u64),
                serial,
                max_block: meter_block,
            },
        )?;
        outputs.push(Output {
            stem: spec.stem,
            buses: spec.buses,
            path: spec.path,
            format: target.format,
            sample_rate: out_rate,
            adapter: RateAdapter::new(sample_rate, out_rate, block, quality),
            sink,
            meter: FileMeter::new(out_rate, meter_block),
            sum_l: vec![0.0; block],
            sum_r: vec![0.0; block],
        });
    }
    Ok(outputs)
}

impl Output {
    /// The signal of this file for `n` frames of the current graph block.
    fn source<'a>(
        &'a mut self,
        graph: &RenderGraph,
        master: (&'a [f32], &'a [f32]),
        include_metronome: bool,
    ) -> (
        &'a [f32],
        &'a [f32],
        &'a mut RateAdapter,
        &'a mut ExportSink,
        &'a mut FileMeter,
    ) {
        let (adapter, sink, meter) = (&mut self.adapter, &mut self.sink, &mut self.meter);
        if self.buses.is_empty() {
            return (master.0, master.1, adapter, sink, meter);
        }
        let n = master.0.len();
        self.sum_l[..n].fill(0.0);
        self.sum_r[..n].fill(0.0);
        for bus in &self.buses {
            if let Some((tap_l, tap_r)) = graph.mixer().stem_output(bus) {
                for i in 0..n {
                    self.sum_l[i] += tap_l[i];
                    self.sum_r[i] += tap_r[i];
                }
            }
        }
        if include_metronome {
            let (metro_l, metro_r) = graph.metronome_output();
            for i in 0..n {
                self.sum_l[i] += metro_l[i];
                self.sum_r[i] += metro_r[i];
            }
        }
        (&self.sum_l[..n], &self.sum_r[..n], adapter, sink, meter)
    }

    fn finish(mut self) -> Result<RenderFileReport, OxitoneError> {
        let (meter, sink) = (&mut self.meter, &mut self.sink);
        self.adapter.finish(|l, r| {
            meter.add_block(l, r);
            sink.write_block(l, r)
        })?;
        let (peak_dbfs, true_peak_dbfs, integrated_lufs) = self.meter.finish();
        let (bit_depth, dither) = self.sink.pcm_encoding().unzip();
        let flac_streamable_subset = self.sink.flac_streamable_subset();
        let target_bitrate_kbps = self.sink.target_bitrate_kbps();
        let frames = self.sink.finish()?;
        Ok(RenderFileReport {
            path: self.path.display().to_string(),
            format: self.format,
            sample_rate: self.sample_rate,
            bit_depth,
            dither,
            flac_streamable_subset,
            target_bitrate_kbps,
            stem: self.stem,
            duration_seconds: frames as f64 / f64::from(self.sample_rate),
            peak_dbfs,
            true_peak_dbfs,
            integrated_lufs,
        })
    }
}

/// Render `window` once and encode every file from the same pass.
pub(crate) fn write_files(
    graph: &mut RenderGraph,
    specs: Vec<FileSpec>,
    window: &Window,
    options: &RenderOptions,
    seed: u64,
    dither_base: u64,
) -> Result<Vec<RenderFileReport>, OxitoneError> {
    let block = graph.block_size();
    let sample_rate = graph.plan().sample_rate;
    let mut outputs = create(
        specs,
        window.frames,
        sample_rate,
        block,
        options,
        seed,
        dither_base,
    )?;
    graph.seek(window.start);
    graph.transport_mut().begin_render(window.start);

    let mut out_l = vec![0.0f32; block];
    let mut out_r = vec![0.0f32; block];
    let total = window.skip + window.frames;
    let mut rendered = 0_u64;
    while rendered < total {
        let n = (total - rendered).min(block as u64) as usize;
        graph.process_offline_block(&mut out_l[..n], &mut out_r[..n])?;
        let from = window.skip.saturating_sub(rendered).min(n as u64) as usize;
        rendered += n as u64;
        if from == n {
            continue;
        }
        for output in &mut outputs {
            let (left, right, adapter, sink, meter) =
                output.source(graph, (&out_l[..n], &out_r[..n]), options.include_metronome);
            adapter.process_block(&left[from..], &right[from..], |l, r| {
                meter.add_block(l, r);
                sink.write_block(l, r)
            })?;
        }
    }
    outputs.into_iter().map(Output::finish).collect()
}
