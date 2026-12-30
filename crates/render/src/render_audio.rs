//! Multi-format single-pass offline audio export (`wav`, `flac`, `mp3`, `ogg`, `m4a`, `aac`).

use std::path::PathBuf;

use oxitone_core::pcg32::{hash64, Hash64Part};
use oxitone_core::wire::{AudioExportFormat, ProjectSnapshot};
use oxitone_core::OxitoneError;
use oxitone_graph::compile::CompileOptions;
use oxitone_graph::PluginRegistry;

use crate::assets::SampleStore;
use crate::build::RenderGraphOptions;
use crate::export::targets::{
    io_err, resolve_single_path, resolve_targets, sanitize, OutputPaths, ResolvedTarget,
};
use crate::export::track_stems::render_track_stems;
use crate::export::{resolve_target_sample_rate, ExportSink, RateAdapter, SinkConfig};
use crate::graph::RenderGraph;
use crate::loudness::FileMeter;
use crate::render_wav::{RenderFileReport, RenderOptions, RenderReport, StemMode};
use crate::transport::resolve_range;
use crate::wav::{check_wav_size, export_dither_seed};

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

/// Compile the graph once and export one or more audio formats (and optional stems).
pub fn render_audio(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
    samples: &SampleStore,
    options: &RenderOptions,
) -> Result<RenderReport, OxitoneError> {
    if options.if_exists == crate::render_wav::OutputPolicy::Number {
        #[cfg(not(target_family = "wasm"))]
        return crate::export::numbered::render(options, |staged| {
            render_pass(snapshot, registry, samples, staged, None)
        });
        #[cfg(target_family = "wasm")]
        return Err(io_err(
            &options.path,
            "Numbered files require a native filesystem",
        ));
    }
    render_pass(snapshot, registry, samples, options, None)
}

pub(crate) fn render_pass(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
    samples: &SampleStore,
    options: &RenderOptions,
    track: Option<&str>,
) -> Result<RenderReport, OxitoneError> {
    let sample_rate = options.sample_rate.unwrap_or(snapshot.sample_rate);
    let block_size = options.block_size.unwrap_or(snapshot.block_size);
    let seed = options.seed.unwrap_or(snapshot.seed);
    let tail_seconds = options.tail_seconds.unwrap_or(0.0);
    let resample_quality = options.resample_quality.unwrap_or_default();

    let graph_options = RenderGraphOptions {
        compile: CompileOptions {
            sample_rate: options.sample_rate,
            block_size: options.block_size,
            seed: options.seed,
            tail_seconds: Some(tail_seconds),
            respect_solo: options.respect_solo,
            resample_quality: Some(resample_quality),
        },
        master_limiter: options.master_limiter,
        respect_solo: options.respect_solo,
        metronome_level: options
            .include_metronome
            .then_some(options.metronome_level.unwrap_or(0.5)),
    };
    let mut graph = RenderGraph::compile(snapshot, registry, samples, &graph_options)?;
    for event in &options.parameter_events {
        graph.enqueue_parameter(event)?;
    }
    let (start, end) = resolve_range(
        options.start.as_ref(),
        options.end.as_ref(),
        graph.plan(),
        &snapshot.markers,
    )?;
    let tail = (tail_seconds * f64::from(sample_rate) + 0.5).floor() as u64;
    let total = end.checked_add(tail).ok_or_else(|| {
        OxitoneError::new(
            oxitone_core::codes::INVALID_PROJECT,
            "render end including tail overflows the frame counter",
        )
    })? - start;
    let targets = resolve_targets(options);

    if options.stems == StemMode::Tracks {
        return render_track_stems(
            snapshot,
            registry,
            samples,
            options,
            &targets,
            sample_rate,
            seed,
            tail_seconds,
            start,
            end,
        );
    }

    let mut specs: Vec<(Option<String>, Vec<String>, PathBuf, &ResolvedTarget)> = Vec::new();
    let multi = targets.len() > 1;
    let mut used_paths = OutputPaths::default();
    match options.stems {
        StemMode::None => {
            for target in &targets {
                let p = resolve_single_path(&options.path, target, multi, &mut used_paths);
                specs.push((None, Vec::new(), p, target));
            }
        }
        StemMode::MixerChannels => {
            std::fs::create_dir_all(&options.path).map_err(|e| {
                io_err(
                    &options.path,
                    format!("cannot create output directory: {e}"),
                )
            })?;
            for target in &targets {
                specs.push((
                    None,
                    Vec::new(),
                    used_paths.stem(&options.path, "master", target.format),
                    target,
                ));
                for bus in graph.mixer().bus_order() {
                    if bus == oxitone_graph::MASTER_MIXER_CHANNEL_ID {
                        continue;
                    }
                    specs.push((
                        Some(bus.clone()),
                        vec![bus.clone()],
                        used_paths.stem(&options.path, &sanitize(&bus), target.format),
                        target,
                    ));
                }
            }
        }
        StemMode::Tracks => unreachable!(),
    }

    let block = block_size as usize;
    // Per-track renders reuse the project seed for synthesis. Separate
    // their quantizer sequences without changing the master or music.
    let dither_base = track.map_or(seed, |id| {
        hash64(&[Hash64Part::Int(seed), Hash64Part::Str(id.into())])
    });

    let mut outputs = Vec::with_capacity(specs.len());
    for (index, (stem, buses, path, target)) in specs.into_iter().enumerate() {
        let out_rate = resolve_target_sample_rate(target.format, sample_rate);
        if target.format == AudioExportFormat::Wav {
            debug_assert_eq!(out_rate, sample_rate);
            check_wav_size(total, 2, target.bit_depth)?;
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
            &path,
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
            stem,
            buses,
            path,
            format: target.format,
            sample_rate: out_rate,
            adapter: RateAdapter::new(sample_rate, out_rate, block, resample_quality),
            sink,
            meter: FileMeter::new(out_rate, meter_block),
            sum_l: vec![0.0; block],
            sum_r: vec![0.0; block],
        });
    }

    if options.stems != StemMode::None {
        graph.mixer_mut().enable_stem_taps(true);
    }
    graph.seek(start);
    graph.transport.begin_render(start);

    let mut out_l = vec![0.0f32; block];
    let mut out_r = vec![0.0f32; block];
    let mut written = 0_u64;
    while written < total {
        let n = ((total - written) as usize).min(block);
        graph.process_offline_block(&mut out_l[..n], &mut out_r[..n])?;
        let (metro_l, metro_r) = graph.metronome_output();
        for output in &mut outputs {
            let (src_l, src_r) = if output.buses.is_empty() {
                (&out_l[..n], &out_r[..n])
            } else {
                output.sum_l[..n].fill(0.0);
                output.sum_r[..n].fill(0.0);
                for bus in &output.buses {
                    if let Some((tap_l, tap_r)) = graph.mixer().stem_output(bus) {
                        for i in 0..n {
                            output.sum_l[i] += tap_l[i];
                            output.sum_r[i] += tap_r[i];
                        }
                    }
                }
                if options.include_metronome {
                    for i in 0..n {
                        output.sum_l[i] += metro_l[i];
                        output.sum_r[i] += metro_r[i];
                    }
                }
                (&output.sum_l[..n], &output.sum_r[..n])
            };
            let meter = &mut output.meter;
            let sink = &mut output.sink;
            output.adapter.process_block(src_l, src_r, |l, r| {
                meter.add_block(l, r);
                sink.write_block(l, r)
            })?;
        }
        written += n as u64;
    }

    let mut files = Vec::with_capacity(outputs.len());
    for mut output in outputs {
        let meter = &mut output.meter;
        let sink = &mut output.sink;
        output.adapter.finish(|l, r| {
            meter.add_block(l, r);
            sink.write_block(l, r)
        })?;
        let (peak_dbfs, true_peak_dbfs, integrated_lufs) = output.meter.finish();
        let (bit_depth, dither) = output.sink.pcm_encoding().unzip();
        let flac_streamable_subset = output.sink.flac_streamable_subset();
        let target_bitrate_kbps = output.sink.target_bitrate_kbps();
        let frames = output.sink.finish()?;
        files.push(RenderFileReport {
            path: output.path.display().to_string(),
            format: output.format,
            sample_rate: output.sample_rate,
            bit_depth,
            dither,
            flac_streamable_subset,
            target_bitrate_kbps,
            stem: output.stem,
            duration_seconds: frames as f64 / f64::from(output.sample_rate),
            peak_dbfs,
            true_peak_dbfs,
            integrated_lufs,
        });
    }
    Ok(RenderReport {
        files,
        graph_latency_frames: graph.graph_latency_frames(),
    })
}
