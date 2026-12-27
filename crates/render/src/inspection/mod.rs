//! Offline, frame-indexed evidence from the same graph that produces native file exports.
mod analysis;
mod bundle;
mod capture;
mod catalog;
mod figure;
mod measure;
mod observations;
mod options;
mod performance;
mod render;
mod score;
mod spectrum;
mod timeline;

use crate::{
    transport::resolve_range, ParameterEventInput, RenderGraph, RenderGraphOptions, SampleStore,
};
use oxitone_core::{
    codes,
    wire::{ProjectSnapshot, ResampleQuality},
    OxitoneError,
};
use oxitone_graph::{compile::CompileOptions, PluginRegistry, MASTER_MIXER_CHANNEL_ID};
use rustfft::FftPlanner;
use serde_json::{json, Value};
use std::collections::BTreeSet;

use capture::{Capture, Signal};
use measure::Measurement;
pub use options::{AudioTap, InspectAudioOptions, ProbeNote, Selection};
use timeline::Timeline;

fn invalid(message: impl Into<String>) -> OxitoneError {
    OxitoneError::new(codes::INVALID_PROJECT, message)
}
fn io_error(err: impl std::fmt::Display) -> OxitoneError {
    OxitoneError::new(codes::ASSET_UNAVAILABLE, format!("audio inspection: {err}"))
}

pub fn inspect_audio(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
    store: &SampleStore,
    options: &InspectAudioOptions,
    events: &[ParameterEventInput],
) -> Result<Value, OxitoneError> {
    if options.path.as_os_str().is_empty()
        || !options.tail_seconds.is_finite()
        || options.tail_seconds < 0.
    {
        return Err(invalid(
            "inspection requires an output directory and finite nonnegative tail",
        ));
    }
    let graph_options = RenderGraphOptions {
        compile: CompileOptions {
            tail_seconds: Some(options.tail_seconds),
            resample_quality: Some(ResampleQuality::Sinc256),
            ..Default::default()
        },
        master_limiter: registry.lookup("oxitone.limiter", "1.0.0").is_some(),
        ..Default::default()
    };
    let compile = |snapshot: &ProjectSnapshot,
                   events: &[ParameterEventInput]|
     -> Result<RenderGraph, OxitoneError> {
        let mut g = RenderGraph::compile(snapshot, registry, store, &graph_options)?;
        for e in events {
            g.enqueue_parameter(e)?;
        }
        g.seek(0);
        g.transport.begin_render(0);
        Ok(g)
    };
    let mut settings = options.clone();
    let probe;
    let (mut project, events) =
        if let Selection::Probe { channel_id, notes } = &mut settings.selection {
            if notes.is_none() {
                store.set_resample_quality(ResampleQuality::Sinc256);
                store.prepare_all(snapshot, snapshot.sample_rate)?;
                let plan = oxitone_graph::compile::compile_plan(
                    snapshot,
                    registry,
                    store,
                    &graph_options.compile,
                )?;
                *notes = Some(performance::probe_notes(&plan, channel_id)?);
            }
            probe = performance::probe(snapshot, channel_id, notes.as_deref().unwrap_or_default())?;
            (&probe, &[][..])
        } else {
            (snapshot, events)
        };
    let mut graph = compile(project, events)?;
    let (start, range_end) = resolve_range(
        options
            .start
            .as_ref()
            .map(crate::RenderPoint::from)
            .as_ref(),
        options.end.as_ref().map(crate::RenderPoint::from).as_ref(),
        &graph.plan,
        &project.markers,
    )?;
    let rate = graph.plan.sample_rate;
    let content_end = graph.plan.tempo.beat_to_frame(graph.plan.content_end_beat);
    let tail = (options.tail_seconds * f64::from(rate)).round() as u64;
    let end = range_end
        .checked_add(tail)
        .filter(|&f| f <= i64::MAX as u64)
        .ok_or_else(|| invalid("inspection interval exceeds transport frame range"))?;
    let timeline = Timeline::new(&graph.plan, &project.markers, start, end)?;
    let mut selected;
    let mut comparison = None;
    let preserve_clock =
        |variant: &mut ProjectSnapshot| -> Result<(), OxitoneError> {
            if snapshot.automation.iter().any(|lane| {
                lane.target.entity_id == snapshot.id && lane.target.parameter_id == "tempo"
            }) {
                let table = oxitone_graph::compile::effective_tempo_table(
                    snapshot,
                    rate,
                    snapshot.seed,
                    options.tail_seconds,
                )?;
                crate::export::targets::freeze_tempo(variant, table);
            }
            Ok(())
        };
    match &options.selection {
        Selection::Audition { track_ids } | Selection::CompareWithout { track_ids } => {
            let audition = matches!(options.selection, Selection::Audition { .. });
            selected = performance::selected(project, track_ids, audition)?;
            preserve_clock(&mut selected)?;
            let variant = compile(&selected, events)?;
            if audition {
                graph = variant;
                project = &selected;
            } else {
                comparison = Some(variant);
            }
        }
        Selection::CompareBypass { instance_id } => {
            let (mut variant, controls) = performance::bypass(project, instance_id, events)?;
            preserve_clock(&mut variant)?;
            comparison = Some(compile(&variant, &controls)?);
        }
        _ => {}
    }
    let mut capture = Capture::default();
    let mut taps = match &options.taps {
        Some(list) if list.is_empty() || list.len() > 32 => {
            return Err(invalid("choose 1..32 taps"))
        }
        Some(list) => list.clone(),
        None => match &options.selection {
            Selection::Probe { channel_id, .. } => vec![AudioTap::Instrument {
                channel_id: channel_id.clone(),
                port: 0,
            }],
            Selection::CompareWithout { .. } | Selection::CompareBypass { .. } => {
                vec![AudioTap::Master]
            }
            _ => std::iter::once(AudioTap::Master)
                .chain(
                    graph
                        .mixer
                        .bus_order()
                        .into_iter()
                        .filter(|b| b != MASTER_MIXER_CHANNEL_ID)
                        .map(|bus_id| AudioTap::MasterSend { bus_id }),
                )
                .collect(),
        },
    };
    if taps.iter().collect::<BTreeSet<_>>().len() != taps.len() {
        return Err(invalid("duplicate inspection tap"));
    }
    if comparison.is_some() {
        taps.retain(|tap| *tap != AudioTap::Master);
        taps.insert(0, AudioTap::Master);
    }
    if taps
        .iter()
        .any(|t| matches!(t, AudioTap::MasterSend { .. }))
    {
        graph.mixer.enable_stem_taps(true);
    }
    for tap in taps {
        capture.signals.push(Signal::resolve(tap, &graph, project)?);
    }
    let output = bundle::Output::new(&options.path)?;
    let dir = output.temp.path();
    let block = graph.block_size;
    let mut planner = FftPlanner::new();
    let mut measurements = Vec::new();
    for (i, s) in capture.signals.iter().enumerate() {
        measurements.push(Measurement::new(
            dir,
            i,
            s.name.clone(),
            json!(s.tap),
            s.latency,
            &timeline,
            block,
            i == 0 || options.taps.is_some(),
            options.include_audio,
            &mut planner,
        )?);
    }
    if let Some(variant) = &comparison {
        if graph.graph_latency_frames() != variant.graph_latency_frames() {
            return Err(invalid("A/B graphs have different master latencies"));
        }
        let alternative = match options.selection {
            Selection::CompareBypass { .. } => ("Master with insert bypassed", "bypassed"),
            _ => ("Master without selected tracks", "withoutTracks"),
        };
        for (name, stage) in [
            alternative,
            ("Master difference (baseline - variant)", "difference"),
        ] {
            measurements.push(Measurement::new(
                dir,
                measurements.len(),
                name.into(),
                json!({"stage":stage}),
                graph.graph_latency_frames(),
                &timeline,
                block,
                true,
                options.include_audio,
                &mut planner,
            )?);
        }
    }
    let mut score = score::Score::new(dir, timeline.columns, &capture.signals)?;
    score.sample_activity(project, &graph, &timeline);
    let paired = comparison
        .map(|variant| compile(project, events).map(|repeat| (variant, repeat)))
        .transpose()?;
    let baseline_repeat = render::window(
        &mut graph,
        paired,
        &mut capture,
        &mut measurements,
        &mut score,
        &timeline,
        end.max(content_end.saturating_add(tail)),
    )?;
    score.finish(&timeline)?;
    for m in &mut measurements {
        m.finish()?;
    }
    output.publish(
        snapshot,
        project,
        &settings,
        &graph,
        content_end,
        &timeline,
        &measurements,
        &score,
        events,
        baseline_repeat,
    )
}
