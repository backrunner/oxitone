//! Control-thread compiler and transport. GPUI and IPC never run on the audio worker.
pub(crate) mod plugins;
mod transport;
mod vst3_control;
use crate::{
    engine::model::{Diagnostic, PlaybackStatus, UiEvent, ViewProject},
    engine::wire::{self, Frame},
};
use oxitone_core::{
    wire::{
        AllowPlugins, NativeCommand, ProjectSnapshot, RegisterOxpOptions, RegisterPluginOptions,
        TransportCommandKind,
    },
    OxitoneError,
};
use oxitone_render::{
    realtime::{RealtimeConfig, RealtimeSession, SimulatedSinkConfig, TransportCmd},
    resolve_parameter_event, ParamTargetIndex, ParameterEventInput, RenderGraph,
    RenderGraphOptions, SampleCache, SampleStore, TransportState,
};
use plugins::LoadedPlugins;
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{mpsc::Sender, Arc},
};
pub use vst3_control::ControlCompleted;

pub struct Engine {
    pub current: Option<Arc<ViewProject>>,
    seen: Option<u64>,
    audio_key: Option<[u8; 32]>,
    graph: Option<Box<RenderGraph>>,
    controls: Option<oxitone_render::plugin_controls::ControlRegistry>,
    param_index: Option<ParamTargetIndex>,
    graph_generation: u64,
    registry: Option<oxitone_graph::PluginRegistry>,
    sample_cache: Arc<SampleCache>,
    session: Option<RealtimeSession>,
    plugins: LoadedPlugins,
    simulated: bool,
    metronome: bool,
    events: Sender<UiEvent>,
}

impl Engine {
    pub fn new(simulated: bool, events: Sender<UiEvent>) -> Self {
        Self {
            current: None,
            seen: None,
            audio_key: None,
            graph: None,
            controls: None,
            param_index: None,
            graph_generation: 0,
            registry: None,
            sample_cache: Arc::new(SampleCache::new()),
            session: None,
            plugins: LoadedPlugins::default(),
            simulated,
            metronome: false,
            events,
        }
    }

    pub fn handle(&mut self, frame: Frame) -> Value {
        let result = match frame {
            Frame::Vst3Instances { snapshot_revision } => {
                return self.vst3_instances(snapshot_revision)
            }
            Frame::Vst3Control { .. } => Err(wire::invalid(
                "VST3 control requires the background backend",
            )),
            Frame::Document { message } => message.validate().map(|()| {
                let _ = self.events.send(UiEvent::Document(message));
            }),
            Frame::Snapshot {
                snapshot,
                asset_base_dir,
                plugins,
                oxp_plugins,
                vst3_plugins,
                plugin_uis,
                allow_plugins,
                load_builtins,
                hash,
            } => self.replace(
                *snapshot,
                asset_base_dir,
                plugins,
                oxp_plugins,
                vst3_plugins,
                allow_plugins,
                load_builtins,
                &hash,
                plugin_uis,
            ),
            Frame::Transport { command } => {
                wire::transport(command).and_then(|cmd| self.transport(cmd))
            }
            Frame::Diagnostic {
                code,
                message,
                path,
            } => {
                let _ = self.events.send(UiEvent::Diagnostic(Diagnostic {
                    code,
                    message,
                    path,
                }));
                Ok(())
            }
            Frame::Status { state } => {
                let _ = self.events.send(UiEvent::Status(state));
                Ok(())
            }
            Frame::Query => Ok(()),
            Frame::Shutdown => {
                let _ = self.events.send(UiEvent::Shutdown);
                Ok(())
            }
        };
        match result {
            Ok(()) => self.state(),
            Err(error) => self.error(error),
        }
    }

    pub fn error(&self, error: OxitoneError) -> Value {
        let _ = self.events.send(UiEvent::Diagnostic(Diagnostic {
            code: error.code.into(),
            message: error.message.clone(),
            path: error.path.clone(),
        }));
        json!({"protocolVersion":"1.0","type":"rejected","code":error.code,"message":error.message,"path":error.path})
    }

    #[allow(clippy::too_many_arguments)]
    fn replace(
        &mut self,
        snapshot: ProjectSnapshot,
        base: String,
        plugins: Vec<RegisterPluginOptions>,
        oxp_plugins: Vec<RegisterOxpOptions>,
        vst3_plugins: Vec<Value>,
        policy: Option<AllowPlugins>,
        load_builtins: Option<bool>,
        hash: &str,
        plugin_uis: Value,
    ) -> Result<(), OxitoneError> {
        if self.seen.is_some_and(|seen| snapshot.revision <= seen) {
            return Ok(());
        }
        self.seen = Some(snapshot.revision);
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(wire::invalid("invalid snapshot hash"));
        }
        // Compute this locally, excluding only UI metadata and the presentation revision.
        // Never trust the runner hash as authorization to skip native graph validation.
        let audio_key = crate::engine::preview_source::audio_key(
            &snapshot,
            &base,
            &plugins,
            &oxp_plugins,
            &vst3_plugins,
            policy,
            load_builtins,
        )?;
        if self.audio_key == Some(audio_key) {
            if let (Some(previous), Some(registry)) = (&self.current, &self.registry) {
                crate::engine::preview_source::validate_ui_refresh(&snapshot, registry)?;
                crate::engine::preview_source::sync_visualizer_taps(&snapshot, &previous.telemetry);
                let project = Arc::new(ViewProject {
                    panels: crate::plugin::layout::registry::resolve(
                        &plugin_uis,
                        &previous.plugins,
                        Some(&previous.panels),
                    ),
                    snapshot,
                    plan: previous.plan.clone(),
                    telemetry: previous.telemetry.clone(),
                    graph_latency: previous.graph_latency,
                    plugins: previous.plugins.clone(),
                    pattern_labels: previous.pattern_labels.clone(),
                    automation_previews: previous.automation_previews.clone(),
                    mixer_strips: Default::default(),
                    playlist: Default::default(),
                    export_source: previous.export_source.clone(),
                    sample_waveforms: previous.sample_waveforms.clone(),
                });
                self.current = Some(project.clone());
                let _ = self.events.send(UiEvent::Accepted(project));
                return Ok(());
            }
        }
        if self.current.as_ref().is_some_and(|current| {
            self.session.is_some()
                && (snapshot.sample_rate != current.snapshot.sample_rate
                    || snapshot.block_size != current.snapshot.block_size)
        }) {
            return Err(wire::invalid(
                "restart preview to change sample rate or block size during a session",
            ));
        }
        let load_builtins_enabled = load_builtins.unwrap_or(true);
        let export_source = crate::export::state::ExportSource {
            asset_base_dir: base.clone(),
            plugins: plugins.clone(),
            oxp_plugins: oxp_plugins.clone(),
            vst3_plugins: vst3_plugins.clone(),
            allow_plugins: policy,
            load_builtins,
        };
        let (registry, loaded, libraries) = LoadedPlugins::load(
            plugins,
            oxp_plugins,
            vst3_plugins,
            policy.unwrap_or(AllowPlugins::SignedOnly),
            load_builtins_enabled,
        )?;
        let master_limiter =
            load_builtins_enabled || registry.lookup("oxitone.limiter", "1.0.0").is_some();
        let store =
            SampleStore::with_shared_cache(Some(PathBuf::from(base)), self.sample_cache.clone());
        let mut graph = Box::new(RenderGraph::compile(
            &snapshot,
            &registry,
            &store,
            &RenderGraphOptions {
                respect_solo: true,
                metronome_level: Some(0.5),
                master_limiter,
                ..Default::default()
            },
        )?);
        let sample_waveforms = {
            use oxitone_graph::compile::PlanSampleProvider;
            let clip_samples: std::collections::HashSet<&str> = snapshot
                .sample_clips
                .iter()
                .map(|clip| clip.sample_id.as_str())
                .collect();
            snapshot
                .samples
                .iter()
                .filter(|s| clip_samples.contains(s.id.as_str()))
                .filter_map(|s| {
                    store.prepared_sample(s).ok().map(|p| {
                        (
                            s.id.clone(),
                            crate::playlist::sample_waveform::SampleWaveform::from_prepared(&p),
                        )
                    })
                })
                .collect()
        };
        graph.set_metronome_enabled(self.metronome);
        let mut catalog = crate::plugin::catalog::collect(&snapshot, &registry, libraries);
        crate::plugin::catalog::collect_instances(&mut catalog, &graph.plugin_controls());
        let project = Arc::new(ViewProject {
            panels: crate::plugin::layout::registry::resolve(
                &plugin_uis,
                &catalog,
                self.current.as_ref().map(|p| &p.panels),
            ),
            plugins: catalog,
            mixer_strips: Default::default(),
            playlist: Default::default(),
            export_source,
            sample_waveforms,
            snapshot,
            plan: graph.plan().into(),
            graph_latency: graph.graph_latency_frames(),
            pattern_labels: Default::default(),
            automation_previews: Default::default(),
            telemetry: graph.enable_preview(),
        });
        let controls = graph.plugin_controls();
        let param_index = ParamTargetIndex::from_graph(&graph);
        let graph_generation = graph.generation();
        if let Some(session) = &self.session {
            session.replace_graph(graph)?;
        } else {
            if let Some(previous) = &self.graph {
                graph.seek(previous.transport().cursor);
                graph.transport_mut().state = previous.transport().state;
                graph.transport_mut().loop_region = previous.transport().loop_region;
            }
            graph.activate_plugin_controls();
            self.graph = Some(graph);
        }
        self.controls = Some(controls);
        self.param_index = Some(param_index);
        self.graph_generation = graph_generation;
        self.registry = Some(registry);
        self.plugins = loaded;
        self.audio_key = Some(audio_key);
        self.current = Some(project.clone());
        let _ = self.events.send(UiEvent::Accepted(project));
        Ok(())
    }

    pub fn playback(&self) -> PlaybackStatus {
        let (faults, fault_nodes) = self.plugins.faults();
        match &self.session {
            Some(session) => {
                let stats = session.snapshot_diagnostics();
                if let Some(event) = stats.events.last() {
                    let _ = self.events.send(UiEvent::Diagnostic(Diagnostic {
                        code: event.code.into(),
                        message: format!("{} (frame {})", event.message(), event.frame),
                        path: None,
                    }));
                }
                let cursor = session.cursor();
                let latency = session.output_latency().map_or(0, |l| l.frames)
                    + self.current.as_ref().map_or(0, |p| p.graph_latency);
                let playing = session.transport_state() == TransportState::Playing;
                PlaybackStatus {
                    cursor,
                    audible: if playing {
                        cursor.saturating_sub(latency)
                    } else {
                        cursor
                    },
                    playing,
                    load: stats.engine_load,
                    xruns: stats.xruns,
                    latency,
                    faults,
                    fault_nodes,
                }
            }
            None => {
                let cursor = self
                    .graph
                    .as_ref()
                    .map_or(0, |graph| graph.transport().cursor);
                PlaybackStatus {
                    cursor,
                    audible: cursor,
                    faults,
                    fault_nodes,
                    ..Default::default()
                }
            }
        }
    }

    pub fn active_graph_generation(&self) -> u64 {
        self.session.as_ref().map_or(
            self.graph_generation,
            RealtimeSession::active_graph_generation,
        )
    }

    pub fn state(&self) -> Value {
        let status = self.playback();
        json!({"protocolVersion":"1.0","documentProtocolVersion":"2.0",
            "engineProtocolVersion":oxitone_core::PROTOCOL_VERSION,"engineVersion":env!("CARGO_PKG_VERSION"),
            "type":"state", "revision":self.current.as_ref().map(|p| p.snapshot.revision.to_string()),
            "seenRevision":self.seen.map(|r| r.to_string()), "activeGraphGeneration":self.active_graph_generation().to_string(),
            "cursor":status.cursor.to_string(), "audibleFrame":status.audible.to_string(),
            "playing":status.playing,"xruns":status.xruns,"pluginFaults":status.faults,
            "tracks":self.current.as_ref().map_or(0, |p| p.snapshot.tracks.len()),
            "patterns":self.current.as_ref().map_or(0, |p| p.snapshot.patterns.len())})
    }

    pub fn publish_playback(&self) {
        let _ = self.events.send(UiEvent::Playback(self.playback()));
    }
}
