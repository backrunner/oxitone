//! RenderGraph assembly from a snapshot + `RenderPlan` (control thread;
//! allocates). Every instrument and effect — embedded built-in, standalone
//! `.oxp`, or third-party ABI 1.0 — is constructed uniformly via the registry;
//! the mixer engine is built from preprocessed specs where beat-unit insert
//! parameters (`timeBeats`-style) are converted to their DSP-facing seconds
//! counterparts (02-domain-spec.md §Mixer: 引擎经 tempo map 换算).

use std::collections::{BTreeMap, BTreeSet};

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{MixerChannelSpec, ProjectSnapshot};
use oxitone_graph::abi::HostContext;
use oxitone_graph::compile::{compile_plan, CompileOptions};
use oxitone_graph::PluginRegistry;
use oxitone_mixer::{DelayLine, MixerEngine};

use crate::assets::SampleStore;
pub(crate) mod configured_registry;
mod instrument;
pub mod plugins;

use crate::channel::ChannelNode;
use crate::clip::ClipNode;
use crate::graph::RenderGraph;
use crate::metronome::Metronome;
use instrument::create_instrument;
use plugins::{create_insert, preprocess_mixer_channel};

fn invalid(message: impl Into<String>, path: impl Into<String>) -> OxitoneError {
    OxitoneError::with_path(codes::INVALID_PROJECT, message, path)
}

/// Master protection limiter plugin (03-audio-runtime-spec.md §数值精度:
/// 默认启用的最终 limiter/clip 保护节点).
pub const MASTER_LIMITER_PLUGIN_ID: &str = "oxitone.limiter";
pub const MASTER_LIMITER_VERSION: &str = "1.0.0";

/// Assembly-time options for `RenderGraph::compile`.
#[derive(Debug, Clone)]
pub struct RenderGraphOptions {
    pub compile: CompileOptions,
    /// Master limiter/clip protection (default on; only diagnostics may
    /// disable it, 03-audio-runtime-spec.md §数值精度).
    pub master_limiter: bool,
    /// Honor Track/channel/bus solo flags (export default off).
    pub respect_solo: bool,
    /// Metronome click level; `None` disables the click.
    pub metronome_level: Option<f32>,
}

impl Default for RenderGraphOptions {
    fn default() -> Self {
        Self {
            compile: CompileOptions::default(),
            master_limiter: true,
            respect_solo: false,
            metronome_level: None,
        }
    }
}

impl RenderGraph {
    /// Validate and compile the snapshot into a playable graph. Control
    /// thread; allocates every runtime buffer.
    pub fn compile(
        snapshot: &ProjectSnapshot,
        registry: &PluginRegistry,
        samples: &SampleStore,
        options: &RenderGraphOptions,
    ) -> Result<Self, OxitoneError> {
        let sample_rate = options.compile.sample_rate.unwrap_or(snapshot.sample_rate);
        let configured_registry = configured_registry::prepare(
            snapshot,
            registry,
            &HostContext {
                sample_rate: f64::from(sample_rate),
                max_block_size: options.compile.block_size.unwrap_or(snapshot.block_size),
            },
        )?;
        let registry = &configured_registry;
        if let Some(quality) = options.compile.resample_quality {
            samples.set_resample_quality(quality);
        }
        samples.prepare_all(snapshot, sample_rate)?;
        let compile = CompileOptions {
            respect_solo: options.respect_solo,
            ..options.compile.clone()
        };
        let plan = compile_plan(snapshot, registry, samples, &compile)?;
        let max_block = plan.block_size;
        let host = HostContext {
            sample_rate: f64::from(sample_rate),
            max_block_size: max_block,
        };
        let bpm0 = plan.tempo.bpm_at_frame(0);

        // Channels (plan order = sorted channel IDs).
        let mut channels = Vec::with_capacity(plan.channels.len());
        let mut latencies = Vec::with_capacity(plan.channels.len());
        for channel_plan in &plan.channels {
            let (instrument, instrument_param_ids, instrument_specs, instrument_initial) =
                create_instrument(
                    channel_plan,
                    &host,
                    registry,
                    samples,
                    &plan.tempo,
                    host.sample_rate,
                    max_block,
                )?;
            let mut inserts = Vec::with_capacity(channel_plan.effect_chain.len());
            for (index, effect) in channel_plan.effect_chain.iter().enumerate() {
                inserts.push(create_insert(
                    effect
                        .instance_id
                        .as_ref()
                        .is_some_and(|id| channel_plan.midi_routes.contains_key(id)),
                    &channel_plan.id,
                    index,
                    effect,
                    &host,
                    registry,
                    samples,
                    host.sample_rate,
                    max_block,
                )?);
            }
            let mut latency = instrument.latency_frames();
            for insert in &inserts {
                latency += insert.instance.latency_frames();
            }
            latencies.push(latency);
            let mut level = oxitone_dsp::gain_pan::OnePoleSmoother::new(host.sample_rate, 20.0);
            level.snap(channel_plan.level as f32);
            let mut pan = oxitone_dsp::gain_pan::OnePoleSmoother::new(host.sample_rate, 20.0);
            pan.snap(channel_plan.pan as f32);
            channels.push(ChannelNode {
                id: channel_plan.id.clone(),
                bus_id: channel_plan.mixer_channel_id.clone(),
                bus_index: 0,
                output_routes: channel_plan
                    .output_routes
                    .iter()
                    .map(|(&index, destination)| {
                        crate::output_route::OutputRoute::new(
                            index,
                            destination.clone(),
                            max_block as usize,
                        )
                    })
                    .collect(),
                instrument,
                instrument_param_ids,
                instrument_specs: instrument_specs.clone(),
                instrument_initial,
                transport: None,
                inserts,
                level,
                pan,
                mute: channel_plan.mute,
                solo: channel_plan.solo,
                swing: channel_plan.swing,
                comp: DelayLine::new(0, max_block as usize),
                dry_l: vec![0.0; max_block as usize],
                dry_r: vec![0.0; max_block as usize],
                wet_l: vec![0.0; max_block as usize],
                wet_r: vec![0.0; max_block as usize],
                out_l: vec![0.0; max_block as usize],
                out_r: vec![0.0; max_block as usize],
                delayed_l: vec![0.0; max_block as usize],
                delayed_r: vec![0.0; max_block as usize],
                notes: Vec::with_capacity(plan.scheduler.events_in_range(0, u64::MAX).len()),
                instrument_staged: oxitone_mixer::parameter_queue::ParameterQueue::new(
                    &instrument_specs,
                ),
                first_block: true,
                note_shift: [0; 128],
                note_active: [false; 128],
            });
        }
        // Uniform channel-path PDC: every channel is delayed so all paths
        // share the longest channel-chain latency (02-domain-spec.md §PDC).
        let channel_latency_max = latencies.iter().copied().max().unwrap_or(0);
        for (channel, &latency) in channels.iter_mut().zip(latencies.iter()) {
            channel.comp = DelayLine::new(channel_latency_max as usize, max_block as usize);
            channel
                .comp
                .set_delay((channel_latency_max - latency) as usize);
            for route in &mut channel.output_routes {
                route.align(
                    (channel_latency_max - channel.instrument.latency_frames()) as usize,
                    max_block as usize,
                );
            }
        }

        // Track membership per channel (for track stems).
        let mut channel_tracks: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut tracks: Vec<&_> = snapshot.tracks.iter().collect();
        oxitone_core::sort::stable_sort_by(&mut tracks, |a, b| a.id.cmp(&b.id));
        for track in tracks {
            let mut channel_ids: Vec<&str> = track.channel_ids.iter().map(String::as_str).collect();
            for clip in snapshot
                .pattern_clips
                .iter()
                .filter(|clip| clip.track_id == track.id && clip.enabled != Some(false))
            {
                if let Some(parts) = snapshot
                    .patterns
                    .iter()
                    .find(|pattern| pattern.id == clip.pattern_id)
                    .and_then(|pattern| pattern.parts.as_ref())
                {
                    channel_ids.extend(parts.iter().map(|part| part.channel_id.as_str()));
                }
            }
            oxitone_core::sort::stable_sort(&mut channel_ids);
            channel_ids.dedup();
            for id in channel_ids {
                channel_tracks
                    .entry(id.to_string())
                    .or_default()
                    .push(track.id.clone());
            }
        }

        // Mixer with beat-unit preprocessing.
        let mut mixer_beat_params = Vec::new();
        let mixer_specs: Vec<MixerChannelSpec> = snapshot
            .mixer_channels
            .iter()
            .map(|spec| preprocess_mixer_channel(spec, registry, bpm0, &mut mixer_beat_params))
            .collect::<Result<_, _>>()?;
        let mut mixer = MixerEngine::build_with_resources(
            host.sample_rate,
            max_block,
            &mixer_specs,
            registry,
            Some(samples),
        )?;
        mixer.set_respect_solo(options.respect_solo);

        // Declared send routes (for host `setParameter` validation of
        // `send.<destinationId>.ratio` targets).
        let mut mixer_sends = BTreeSet::new();
        for spec in &mixer_specs {
            for send in &spec.sends {
                mixer_sends.insert((spec.id.clone(), send.destination_id.clone()));
            }
        }

        // Sample clips.
        let clips: Vec<ClipNode> = plan
            .sample_clips
            .iter()
            .map(|clip| ClipNode::new(clip, sample_rate, max_block as usize))
            .collect();

        // Master protection limiter.
        let mut limiter_latency = 0;
        let limiter = if options.master_limiter {
            let plugin = registry
                .lookup(MASTER_LIMITER_PLUGIN_ID, MASTER_LIMITER_VERSION)
                .ok_or_else(|| {
                    invalid("master limiter plugin is not registered", "$.engineOptions")
                })?;
            let limiter_params = BTreeMap::from([("ceilingDb".to_string(), 0.0)]);
            let empty_res = oxitone_graph::PluginResources::new();
            let create_ctx = oxitone_graph::CreateContext {
                host: &host,
                resample_quality: options
                    .compile
                    .resample_quality
                    .unwrap_or(oxitone_core::wire::ResampleQuality::Sinc256),
                parameters: &limiter_params,
                state: None,
                resources: &empty_res,
                callbacks: None,
            };
            let mut instance = plugin.try_create_v3(&create_ctx)?;
            instance.try_prepare(host.sample_rate, max_block)?;
            if !instance.initial_parameters_applied() {
                let params = [oxitone_graph::abi::ParameterEvent {
                    frame_offset: 0,
                    parameter_id: "ceilingDb",
                    value: 0.0,
                }];
                let in_l = [0.0f32; 1];
                let in_r = [0.0f32; 1];
                let mut out_l = [0.0f32; 1];
                let mut out_r = [0.0f32; 1];
                let inputs: [&[f32]; 2] = [&in_l, &in_r];
                let mut outputs: [&mut [f32]; 2] = [&mut out_l, &mut out_r];
                let mut ctx = oxitone_graph::ProcessContext {
                    frames: 1,
                    sample_rate: host.sample_rate,
                    inputs: &inputs,
                    outputs: &mut outputs,
                    note_events: &[],
                    parameter_events: &params,
                    sidechain: None,
                    transport: None,
                };
                instance.process(&mut ctx);
                instance.reset();
            }
            limiter_latency = instance.latency_frames();
            Some(instance)
        } else {
            None
        };

        let metronome = options
            .metronome_level
            .map(|level| Metronome::new(&plan, level));

        let controls =
            crate::plugin_controls::ControlGraph::collect(snapshot, &channels, &mixer, registry)?;
        Ok(RenderGraph::new(
            plan,
            channels,
            channel_tracks,
            clips,
            mixer,
            mixer_beat_params,
            mixer_sends,
            limiter,
            limiter_latency,
            channel_latency_max,
            metronome,
            options.respect_solo,
            controls,
        ))
    }
}
