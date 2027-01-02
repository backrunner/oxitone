//! Multi-format single-pass offline audio export (`wav`, `flac`, `mp3`, `ogg`, `m4a`, `aac`).

use oxitone_core::pcg32::{hash64, Hash64Part};
use oxitone_core::wire::ProjectSnapshot;
use oxitone_core::OxitoneError;
use oxitone_graph::compile::CompileOptions;
use oxitone_graph::PluginRegistry;

use crate::assets::SampleStore;
use crate::build::RenderGraphOptions;
use crate::export::targets::{
    io_err, resolve_single_path, resolve_targets, sanitize, OutputPaths, ResolvedTarget,
};
use crate::export::track_mixdown::render_track_mixdown;
use crate::export::track_stems::render_track_stems;
use crate::export::write::{write_files, FileSpec, Window};
use crate::graph::RenderGraph;
use crate::render_wav::{RenderOptions, RenderReport, StemMode};
use crate::transport::resolve_range;

/// Compile the graph once and export one or more audio formats (and optional stems).
pub fn render_audio(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
    samples: &SampleStore,
    options: &RenderOptions,
) -> Result<RenderReport, OxitoneError> {
    let render = |options: &RenderOptions| match &options.track {
        Some(track) => render_track_mixdown(snapshot, registry, samples, options, track),
        None => render_pass(snapshot, registry, samples, options, None),
    };
    if options.if_exists == crate::render_wav::OutputPolicy::Number {
        #[cfg(not(target_family = "wasm"))]
        return crate::export::numbered::render(options, render);
        #[cfg(target_family = "wasm")]
        return Err(io_err(
            &options.path,
            "Numbered files require a native filesystem",
        ));
    }
    render(options)
}

/// Compile the performance for offline rendering, with the host's parameter changes queued.
pub(crate) fn compile_graph(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
    samples: &SampleStore,
    options: &RenderOptions,
) -> Result<RenderGraph, OxitoneError> {
    let graph_options = RenderGraphOptions {
        compile: CompileOptions {
            sample_rate: options.sample_rate,
            block_size: options.block_size,
            seed: options.seed,
            tail_seconds: Some(options.tail_seconds.unwrap_or(0.0)),
            respect_solo: options.respect_solo,
            resample_quality: Some(options.resample_quality.unwrap_or_default()),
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
    Ok(graph)
}

/// The last frame to write, including the requested tail.
pub(crate) fn tail_frames(
    end: u64,
    tail_seconds: f64,
    sample_rate: u32,
) -> Result<u64, OxitoneError> {
    let tail = (tail_seconds * f64::from(sample_rate) + 0.5).floor() as u64;
    end.checked_add(tail).ok_or_else(|| {
        OxitoneError::new(
            oxitone_core::codes::INVALID_PROJECT,
            "render end including tail overflows the frame counter",
        )
    })
}

pub(crate) fn render_pass(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
    samples: &SampleStore,
    options: &RenderOptions,
    track: Option<&str>,
) -> Result<RenderReport, OxitoneError> {
    let sample_rate = options.sample_rate.unwrap_or(snapshot.sample_rate);
    let seed = options.seed.unwrap_or(snapshot.seed);
    let tail_seconds = options.tail_seconds.unwrap_or(0.0);
    let mut graph = compile_graph(snapshot, registry, samples, options)?;
    let (start, end) = resolve_range(
        options.start.as_ref(),
        options.end.as_ref(),
        graph.plan(),
        &snapshot.markers,
    )?;
    let window = Window {
        start,
        frames: tail_frames(end, tail_seconds, sample_rate)? - start,
        skip: 0,
    };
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
    if let Some(track) = track {
        graph.play_only_track(track);
    }
    let specs = file_specs(&graph, options, &targets)?;
    // Per-track renders reuse the project seed for synthesis. Separate
    // their quantizer sequences without changing the master or music.
    let dither_base = track.map_or(seed, |id| {
        hash64(&[Hash64Part::Int(seed), Hash64Part::Str(id.into())])
    });
    if options.stems != StemMode::None {
        graph.mixer_mut().enable_stem_taps(true);
    }
    let files = write_files(&mut graph, specs, &window, options, seed, dither_base)?;
    Ok(RenderReport {
        files,
        graph_latency_frames: graph.graph_latency_frames(),
    })
}

/// The master file, and one file per mixer bus when bus stems are requested.
fn file_specs<'a>(
    graph: &RenderGraph,
    options: &RenderOptions,
    targets: &'a [ResolvedTarget],
) -> Result<Vec<FileSpec<'a>>, OxitoneError> {
    let mut used = OutputPaths::default();
    if options.stems == StemMode::None {
        return Ok(targets
            .iter()
            .map(|target| FileSpec {
                stem: None,
                buses: Vec::new(),
                path: resolve_single_path(&options.path, target, targets.len() > 1, &mut used),
                target,
            })
            .collect());
    }
    std::fs::create_dir_all(&options.path).map_err(|e| {
        io_err(
            &options.path,
            format!("cannot create output directory: {e}"),
        )
    })?;
    let mut specs = Vec::new();
    for target in targets {
        specs.push(FileSpec {
            stem: None,
            buses: Vec::new(),
            path: used.stem(&options.path, "master", target.format),
            target,
        });
        for bus in graph.mixer().bus_order() {
            if bus == oxitone_graph::MASTER_MIXER_CHANNEL_ID {
                continue;
            }
            specs.push(FileSpec {
                stem: Some(bus.clone()),
                path: used.stem(&options.path, &sanitize(&bus), target.format),
                buses: vec![bus],
                target,
            });
        }
    }
    Ok(specs)
}
