//! Realtime playback, transport commands, device discovery, latency, and diagnostics.

use oxitone_core::beat::Beat;
use oxitone_core::wire::{AudioBackend, EngineOptions, NativeCommand, TransportCommandKind};
use oxitone_core::{codes, OxitoneError};
#[cfg(not(target_family = "wasm"))]
use oxitone_render::realtime::{
    DiagnosticsSnapshot, OutputLatencyReport, RealtimeConfig, RealtimeSession, SessionStartError,
    SimulatedSinkConfig, TransportCmd,
};
use oxitone_render::{RenderGraph, TransportState};

use crate::engine::{not_compiled, Engine};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Position {
    Frame(u64),
    Beat(Beat),
    Seconds(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopFrames {
    pub start_frame: u64,
    pub end_frame: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PlayRequest {
    pub from: Option<Position>,
    pub loop_region: Option<LoopFrames>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportSnapshot {
    pub state: TransportState,
    pub cursor: u64,
}

#[cfg(not(target_family = "wasm"))]
#[derive(Debug, Clone)]
pub struct EngineDiagnostics {
    pub state: TransportState,
    pub cursor: u64,
    pub snapshot: DiagnosticsSnapshot,
}

#[cfg(not(target_family = "wasm"))]
/// Enumerate available CoreAudio output devices (default device first).
pub fn list_output_devices() -> Result<Vec<oxitone_io_macos::OutputDeviceInfo>, OxitoneError> {
    oxitone_io_macos::list_output_devices()
}

#[cfg(not(target_family = "wasm"))]
fn realtime_config(options: Option<&EngineOptions>) -> RealtimeConfig {
    let mut config = RealtimeConfig::default();
    if let Some(options) = options {
        if let Some(blocks) = options.render_ahead_blocks {
            config.render_ahead_blocks = blocks.clamp(2, 16);
        }
        if let Some(mode) = options.latency_mode {
            config.latency_mode = mode;
        }
        if let Some(policy) = options.device_rate_policy {
            config.device_rate_policy = policy;
        }
        if let Some(policy) = options.device_change_policy {
            config.device_change_policy = policy;
        }
        config.output_device_id = options.output_device_id.clone();
    }
    config
}

#[cfg(not(target_family = "wasm"))]
fn start_session(
    graph: RenderGraph,
    config: RealtimeConfig,
    backend: AudioBackend,
) -> Result<RealtimeSession, SessionStartError> {
    if backend == AudioBackend::Simulated {
        let sink = SimulatedSinkConfig {
            sample_rate: graph.sample_rate(),
            frames_per_slice: graph.block_size() as u32,
            channels: 2,
            latency_frames: 0,
            safety_offset_frames: 0,
        };
        RealtimeSession::start_simulated(Box::new(graph), config, sink, None)
    } else {
        RealtimeSession::start(Box::new(graph), config)
    }
}

fn resolve_graph_position(
    graph: &RenderGraph,
    position: Option<Position>,
) -> Result<Option<u64>, OxitoneError> {
    match position {
        Some(Position::Frame(frame)) => Ok(Some(frame)),
        Some(Position::Beat(beat)) => Ok(Some(graph.plan().tempo.beat_to_frame(beat))),
        Some(Position::Seconds(seconds)) => Ok(Some(graph.plan().tempo.seconds_to_frame(seconds)?)),
        None => Ok(None),
    }
}

#[cfg(not(target_family = "wasm"))]
fn resolve_session_position(
    session: &RealtimeSession,
    position: Option<Position>,
) -> Result<Option<u64>, OxitoneError> {
    match position {
        Some(Position::Frame(frame)) => Ok(Some(frame)),
        Some(Position::Beat(beat)) => Ok(Some(session.beat_to_frame(beat))),
        Some(Position::Seconds(seconds)) => Ok(Some(session.seconds_to_frame(seconds)?)),
        None => Ok(None),
    }
}

impl Engine {
    #[cfg(not(target_family = "wasm"))]
    pub fn play(&mut self, request: PlayRequest) -> Result<TransportSnapshot, OxitoneError> {
        let loop_region = request.loop_region.map(|r| (r.start_frame, r.end_frame));
        if let Some(session) = self.session.as_ref() {
            let from = resolve_session_position(session, request.from)?;
            let (state, cursor) = session.transport(TransportCmd::Play { from, loop_region })?;
            return Ok(TransportSnapshot { state, cursor });
        }

        // Resolve positions before moving the graph into the session so invalid timecodes preserve it.
        let position = {
            let graph = self.graph.as_ref().ok_or_else(not_compiled)?;
            resolve_graph_position(graph, request.from)?
        };
        let graph = self.graph.take().ok_or_else(not_compiled)?;
        let config = realtime_config(self.options.as_ref());
        match start_session(graph, config, self.audio_backend()) {
            Ok(session) => {
                let (state, cursor) = session.transport(TransportCmd::Play {
                    from: position,
                    loop_region,
                })?;
                self.session = Some(session);
                Ok(TransportSnapshot { state, cursor })
            }
            Err(failure) => {
                let mut graph = *failure.graph;
                graph.transport_mut().pause();
                self.graph = Some(graph);
                Err(failure.error)
            }
        }
    }

    pub fn pause(&mut self) -> Result<TransportSnapshot, OxitoneError> {
        #[cfg(not(target_family = "wasm"))]
        if let Some(session) = self.session.as_ref() {
            let (state, cursor) = session.transport(TransportCmd::Pause)?;
            return Ok(TransportSnapshot { state, cursor });
        }
        let graph = self.graph.as_mut().ok_or_else(not_compiled)?;
        graph.transport_mut().pause();
        Ok(TransportSnapshot {
            state: graph.state(),
            cursor: graph.transport().cursor,
        })
    }

    pub fn stop(&mut self) -> Result<TransportSnapshot, OxitoneError> {
        #[cfg(not(target_family = "wasm"))]
        if let Some(session) = self.session.as_ref() {
            let (state, cursor) = session.transport(TransportCmd::Stop)?;
            return Ok(TransportSnapshot { state, cursor });
        }
        let graph = self.graph.as_mut().ok_or_else(not_compiled)?;
        graph.transport_mut().stop();
        graph.seek(0);
        Ok(TransportSnapshot {
            state: graph.state(),
            cursor: graph.transport().cursor,
        })
    }

    pub fn seek(&mut self, position: Position) -> Result<TransportSnapshot, OxitoneError> {
        #[cfg(not(target_family = "wasm"))]
        if let Some(session) = self.session.as_ref() {
            let frame = resolve_session_position(session, Some(position))?
                .expect("seek position is always Some");
            let (state, cursor) = session.transport(TransportCmd::Seek { frame })?;
            return Ok(TransportSnapshot { state, cursor });
        }
        let graph = self.graph.as_mut().ok_or_else(not_compiled)?;
        let frame =
            resolve_graph_position(graph, Some(position))?.expect("seek position is always Some");
        graph.seek(frame);
        Ok(TransportSnapshot {
            state: graph.state(),
            cursor: graph.transport().cursor,
        })
    }

    #[cfg(not(target_family = "wasm"))]
    /// Execute a versioned wire transport command (shared with N-API).
    pub fn enqueue_wire_transport(
        &mut self,
        command: NativeCommand,
    ) -> Result<TransportSnapshot, OxitoneError> {
        let NativeCommand::Transport {
            command,
            frame,
            beat,
            seconds,
            loop_region,
        } = command
        else {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "enqueueTransport expects a {type:'transport'} command",
            ));
        };
        if u8::from(frame.is_some()) + u8::from(beat.is_some()) + u8::from(seconds.is_some()) > 1 {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "transport command takes exactly one of frame, beat or seconds",
            ));
        }
        let position = match (frame, beat, seconds) {
            (Some(frame), None, None) => Some(Position::Frame(frame)),
            (None, Some(beat), None) => Some(Position::Beat(beat)),
            (None, None, Some(seconds)) => Some(Position::Seconds(seconds)),
            (None, None, None) => None,
            _ => unreachable!("checked above"),
        };
        let loop_region = loop_region.map(|r| LoopFrames {
            start_frame: r.start_frame,
            end_frame: r.end_frame,
        });
        match command {
            TransportCommandKind::Play => self.play(PlayRequest {
                from: position,
                loop_region,
            }),
            TransportCommandKind::Pause => self.pause(),
            TransportCommandKind::Stop => self.stop(),
            TransportCommandKind::Seek => {
                let pos = position.ok_or_else(|| {
                    OxitoneError::new(
                        codes::INVALID_PROJECT,
                        "seek requires a frame or beat position",
                    )
                })?;
                self.seek(pos)
            }
        }
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn output_latency(&self) -> Result<OutputLatencyReport, OxitoneError> {
        let session = self.session.as_ref().ok_or_else(|| {
            OxitoneError::new(
                codes::DEVICE_UNAVAILABLE,
                "engine has no active output; call play first",
            )
        })?;
        session.output_latency()
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn diagnostics(&self) -> Result<EngineDiagnostics, OxitoneError> {
        let session = self.session.as_ref().ok_or_else(|| {
            OxitoneError::new(
                codes::DEVICE_UNAVAILABLE,
                "engine has no realtime session; call play first",
            )
        })?;
        Ok(EngineDiagnostics {
            state: session.transport_state(),
            cursor: session.cursor(),
            snapshot: session.snapshot_diagnostics(),
        })
    }
}
