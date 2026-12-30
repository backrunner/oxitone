//! Publish a control-thread snapshot without querying the worker from the UI.
use super::Engine;
use crate::engine::model::{Diagnostic, PlaybackStatus, UiEvent, WorkerTiming};
use oxitone_render::{realtime::RealtimeSession, TransportState};
use serde_json::{json, Value};

impl Engine {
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
                    worker: WorkerTiming {
                        blocks: stats.blocks,
                        deadline_misses: stats.deadline_misses,
                        p95_upper_ns: stats.block_time_p95_ns,
                        p99_upper_ns: stats.block_time_p99_ns,
                        max_upper_ns: stats.block_time_max_ns,
                        buffered_frames: stats.ring_occupancy_frames,
                    },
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
