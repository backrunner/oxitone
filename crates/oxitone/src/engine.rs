//! Stateful engine host compiling `ProjectSnapshot`s and routing runtime parameters.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use oxitone_core::wire::{
    check_snapshot_version, AudioBackend, EngineOptions, ProjectSnapshot, RegisteredOxp,
};
use oxitone_core::{codes, OxitoneError};
use oxitone_graph::{Plugin, PluginRegistry};
use oxitone_render::plugin_controls::ControlRegistry;
#[cfg(not(target_family = "wasm"))]
use oxitone_render::realtime::RealtimeSession;
#[cfg(target_os = "macos")]
use oxitone_render::vst3::Vst3Plugin;
use oxitone_render::{
    builtin_registry, resolve_parameter_event, ParamTargetIndex, ParameterEventInput, RenderGraph,
    RenderGraphOptions, SampleCache, SampleStore,
};

use crate::project_file::{validate_local_path, LoadedProject};

/// Compile-time asset base resolution options.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompileOptions {
    pub asset_base_dir: Option<PathBuf>,
}

/// Pure Rust Oxitone runtime host owning plugin registrations, compiled graph, and playback session.
pub struct Engine {
    pub(crate) options: Option<EngineOptions>,
    pub(crate) plugins: PluginRegistry,
    pub(crate) dynamic_plugins: BTreeMap<(String, String), Arc<oxitone_render::plugins::CPlugin>>,
    pub(crate) oxp_plugins: BTreeMap<(String, String), RegisteredOxp>,
    pub(crate) native_plugins: BTreeMap<(String, String), Arc<dyn Plugin>>,
    #[cfg(target_os = "macos")]
    pub(crate) vst3_plugins: BTreeMap<(String, String), Arc<Vst3Plugin>>,
    pub(crate) last_revision: Option<u64>,
    pub(crate) graph: Option<RenderGraph>,
    pub(crate) controls: Option<ControlRegistry>,
    #[cfg(not(target_family = "wasm"))]
    pub(crate) session: Option<RealtimeSession>,
    pub(crate) param_index: Option<ParamTargetIndex>,
    // The graph may have moved to a session. Host events remain in its frame domain.
    event_sample_rate: Option<u32>,
    parameter_events: Vec<ParameterEventInput>,
    pub(crate) sample_cache: Arc<SampleCache>,
}

pub(crate) fn not_compiled() -> OxitoneError {
    OxitoneError::new(
        codes::INVALID_PROJECT,
        "engine has no compiled graph; call compile first",
    )
}

fn graph_options(options: Option<&EngineOptions>) -> RenderGraphOptions {
    let mut graph_options = RenderGraphOptions {
        respect_solo: true,
        ..Default::default()
    };
    if let Some(options) = options {
        graph_options.compile.sample_rate = options.sample_rate;
        graph_options.compile.block_size = options.block_size;
        if let Some(metronome) = &options.metronome {
            graph_options.metronome_level = metronome
                .enabled
                .then_some(metronome.level.unwrap_or(0.5) as f32);
        }
    }
    graph_options
}

impl Engine {
    /// Create a new engine host, optionally loading built-in plugins (`loadBuiltins`, default true).
    pub fn new(options: Option<EngineOptions>) -> Result<Self, OxitoneError> {
        let load_builtins = options
            .as_ref()
            .and_then(|o| o.load_builtins)
            .unwrap_or(true);
        let plugins = if load_builtins {
            builtin_registry()?
        } else {
            PluginRegistry::new()
        };
        Ok(Self {
            options,
            plugins,
            dynamic_plugins: BTreeMap::new(),
            oxp_plugins: BTreeMap::new(),
            native_plugins: BTreeMap::new(),
            #[cfg(target_os = "macos")]
            vst3_plugins: BTreeMap::new(),
            last_revision: None,
            graph: None,
            controls: None,
            #[cfg(not(target_family = "wasm"))]
            session: None,
            param_index: None,
            event_sample_rate: None,
            parameter_events: Vec::new(),
            sample_cache: Arc::new(SampleCache::new()),
        })
    }

    /// Create an engine host with default `EngineOptions`.
    pub fn default_engine() -> Result<Self, OxitoneError> {
        Self::new(None)
    }

    pub(crate) fn load_builtins_enabled(&self) -> bool {
        self.options
            .as_ref()
            .and_then(|o| o.load_builtins)
            .unwrap_or(true)
    }

    pub fn options(&self) -> Option<&EngineOptions> {
        self.options.as_ref()
    }

    pub fn audio_backend(&self) -> AudioBackend {
        self.options
            .as_ref()
            .and_then(|options| options.audio_backend)
            .unwrap_or(AudioBackend::Device)
    }

    pub fn last_revision(&self) -> Option<u64> {
        self.last_revision
    }

    pub fn plugin_controls(&self) -> Option<ControlRegistry> {
        self.controls.clone()
    }

    /// Compile `snapshot` using the process working directory for relative sample URIs.
    pub fn compile(&mut self, snapshot: &ProjectSnapshot) -> Result<(), OxitoneError> {
        self.compile_with_options(snapshot, &CompileOptions::default())
    }

    /// Compile `snapshot` and hot-swap the active realtime session if playing.
    pub fn compile_with_options(
        &mut self,
        snapshot: &ProjectSnapshot,
        compile_options: &CompileOptions,
    ) -> Result<(), OxitoneError> {
        check_snapshot_version(snapshot)?;
        if let Some(base) = &compile_options.asset_base_dir {
            if validate_local_path(base, "assetBaseDir").is_err() {
                return Err(OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    "assetBaseDir must be a nonempty local path",
                    "assetBaseDir",
                ));
            }
        }
        let mut options = graph_options(self.options.as_ref());
        if !self.load_builtins_enabled()
            && self.plugins.lookup("oxitone.limiter", "1.0.0").is_none()
        {
            options.master_limiter = false;
        }
        let mut graph = RenderGraph::compile(
            snapshot,
            &self.plugins,
            &SampleStore::with_shared_cache(
                compile_options.asset_base_dir.clone(),
                self.sample_cache.clone(),
            ),
            &options,
        )?;
        let sample_rate = graph.plan().sample_rate;
        let param_index = ParamTargetIndex::from_graph(&graph);
        let controls = graph.plugin_controls();

        #[cfg(not(target_family = "wasm"))]
        if let Some(session) = self.session.as_ref() {
            session.replace_graph(Box::new(graph))?;
            self.graph = None;
        } else {
            if let Some(previous) = self.graph.as_ref() {
                graph.inherit_transport(previous)?;
            }
            graph.activate_plugin_controls();
            self.graph = Some(graph);
        }
        #[cfg(target_family = "wasm")]
        {
            if let Some(previous) = self.graph.as_ref() {
                graph.inherit_transport(previous)?;
            }
            graph.activate_plugin_controls();
            self.graph = Some(graph);
        }

        self.controls = Some(controls);
        self.last_revision = Some(snapshot.revision);
        self.param_index = Some(param_index);
        self.event_sample_rate = Some(sample_rate);
        self.parameter_events.clear();
        Ok(())
    }

    /// Compile a [`LoadedProject`] using its verified `asset_base_dir`.
    pub fn compile_project(&mut self, project: &LoadedProject) -> Result<(), OxitoneError> {
        self.compile_with_options(
            &project.snapshot,
            &CompileOptions {
                asset_base_dir: Some(project.asset_base_dir.clone()),
            },
        )
    }

    /// Schedule a physical-value parameter update on the compiled graph or live session.
    pub fn set_parameter(
        &mut self,
        entity_id: impl Into<String>,
        parameter_id: impl Into<String>,
        value: f64,
        at_frame: Option<u64>,
    ) -> Result<(), OxitoneError> {
        let mut event = ParameterEventInput {
            entity_id: entity_id.into(),
            parameter_id: parameter_id.into(),
            value,
            at_frame,
        };
        #[cfg(not(target_family = "wasm"))]
        if let Some(session) = self.session.as_ref() {
            let index = self.param_index.as_ref().ok_or_else(not_compiled)?;
            let resolved = resolve_parameter_event(index, &event, session.cursor())?;
            event.at_frame = Some(resolved.frame);
            session.enqueue_parameter(resolved)?;
            self.parameter_events.push(event);
            return Ok(());
        }
        let graph = self.graph.as_mut().ok_or_else(not_compiled)?;
        event.at_frame.get_or_insert(graph.transport().cursor);
        graph.enqueue_parameter(&event)?;
        self.parameter_events.push(event);
        Ok(())
    }
    /// Replay accepted events at the same elapsed time. Frame conversion never
    /// changes the original schedule, even across multiple offline passes.
    pub(crate) fn events_at_rate(
        &self,
        rate: u32,
    ) -> Result<Vec<ParameterEventInput>, OxitoneError> {
        let mut events = self.parameter_events.clone();
        if let Some(from) = self.event_sample_rate.filter(|&from| from != rate) {
            for event in &mut events {
                if let Some(frame) = event.at_frame {
                    event.at_frame = Some(
                        oxitone_core::rescale_frame(frame, from, rate).ok_or_else(|| {
                            OxitoneError::new(
                                codes::INVALID_PROJECT,
                                "invalid parameter frame at the requested sample rate",
                            )
                        })?,
                    );
                }
            }
        }
        Ok(events)
    }
}
