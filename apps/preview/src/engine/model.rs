//! Immutable presentation data derived from the accepted authoring snapshot.
use oxitone_core::{wire::ProjectSnapshot, Beat};
use oxitone_graph::compile::RenderPlan;
use oxitone_render::preview::PreviewTelemetry;
use oxitone_transport::{timesig::CompiledTimeSignatureMap, CompiledTempoMap};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

pub struct ViewProject {
    pub snapshot: ProjectSnapshot,
    pub plan: ViewPlan,
    pub telemetry: Arc<PreviewTelemetry>,
    pub graph_latency: u64,
    pub pattern_labels: OnceLock<HashMap<String, String>>,
    pub automation_previews: OnceLock<HashMap<String, Arc<oxitone_graph::compile::CompiledLane>>>,
    pub plugins: crate::plugin::catalog::Catalog,
    pub panels: crate::plugin::layout::registry::Panels,
    pub mixer_strips: OnceLock<Vec<crate::mixer::model::Strip>>,
    pub playlist: crate::playlist::cache::PlaylistCache,
    pub export_source: crate::export::state::ExportSource,
    pub sample_waveforms: HashMap<String, Arc<crate::playlist::sample_waveform::SampleWaveform>>,
}

#[derive(Clone)]
pub struct ViewPlan {
    pub tempo: CompiledTempoMap,
    pub time_signatures: CompiledTimeSignatureMap,
    pub content_end_beat: Beat,
    pub samples: HashMap<String, ViewSample>,
}
#[derive(Clone)]
pub struct ViewSample {
    pub start: u64,
    pub end: u64,
    pub offset_frames: u64,
    pub loop_region: Option<oxitone_graph::ClipLoop>,
    pub unit_beats: f64,
    pub duration_beats: f64,
}
impl From<&RenderPlan> for ViewPlan {
    fn from(plan: &RenderPlan) -> Self {
        Self {
            tempo: plan.tempo.clone(),
            time_signatures: plan.time_signatures.clone(),
            content_end_beat: plan.content_end_beat,
            samples: plan
                .sample_clips
                .iter()
                .map(|c| {
                    (
                        c.id.clone(),
                        ViewSample {
                            start: c.start_frame,
                            end: c.end_frame,
                            offset_frames: c.source_offset_frames,
                            loop_region: c.loop_region,
                            unit_beats: c.unit_beats,
                            duration_beats: c.duration_beats.to_f64(),
                        },
                    )
                })
                .collect(),
        }
    }
}

impl ViewProject {
    pub fn pattern_label(&self, id: &str) -> String {
        self.pattern_labels
            .get_or_init(|| self.build_pattern_labels())
            .get(id)
            .cloned()
            .unwrap_or_else(|| "Pattern".into())
    }
    fn build_pattern_labels(&self) -> HashMap<String, String> {
        let mut clips: Vec<_> = self.snapshot.pattern_clips.iter().collect();
        clips.sort_by(|a, b| {
            self.clip_bounds(a)
                .0
                .total_cmp(&self.clip_bounds(b).0)
                .then(a.track_id.cmp(&b.track_id))
                .then(a.id.cmp(&b.id))
        });
        let mut patterns: Vec<&str> = Vec::new();
        for pattern in clips
            .iter()
            .map(|c| c.pattern_id.as_str())
            .chain(self.snapshot.patterns.iter().map(|p| p.id.as_str()))
        {
            if !patterns.contains(&pattern) {
                patterns.push(pattern);
            }
        }
        patterns
            .into_iter()
            .enumerate()
            .map(|(i, id)| {
                let label = self
                    .snapshot
                    .patterns
                    .iter()
                    .find(|p| p.id == id)
                    .and_then(|p| p.name.clone())
                    .unwrap_or_else(|| format!("Pattern {:02}", i + 1));
                (id.to_owned(), label)
            })
            .collect()
    }
    pub fn first_in_order(&self, tracks: &[String]) -> Option<String> {
        tracks
            .iter()
            .find_map(|id| self.first_on_track(id))
            .map(|clip| clip.id.clone())
    }
    pub fn initial_clip(&self) -> Option<&oxitone_core::wire::PatternClipSpec> {
        self.snapshot
            .tracks
            .iter()
            .find_map(|track| self.first_on_track(&track.id))
    }
    fn first_on_track(&self, id: &str) -> Option<&oxitone_core::wire::PatternClipSpec> {
        self.snapshot
            .pattern_clips
            .iter()
            .filter(|c| c.track_id == id)
            .min_by(|a, b| {
                a.start_beat
                    .to_f64()
                    .total_cmp(&b.start_beat.to_f64())
                    .then(a.id.cmp(&b.id))
            })
    }
    pub fn beat(&self, frame: u64) -> f64 {
        self.plan.tempo.frame_to_beat(frame).to_f64()
    }
    /// Mean tempo over `length` beats from `start`, or the tempo at `start` for an empty span.
    pub fn mean_bpm(&self, start: f64, length: f64) -> f64 {
        let wire = |beat: f64| Beat::from_f64(beat.max(0.0)).unwrap_or(Beat::ZERO);
        let seconds = |beat: f64| self.plan.tempo.beat_to_seconds(wire(beat));
        let elapsed = seconds(start + length) - seconds(start);
        if length > 0.0 && elapsed > 0.0 {
            length * 60.0 / elapsed
        } else {
            self.plan.tempo.bpm_at_beat(start.max(0.0))
        }
    }
    pub fn end(&self) -> f64 {
        *self.playlist.end.get_or_init(|| self.content_end())
    }
    fn content_end(&self) -> f64 {
        // Disabled clips remain visible even though they do not extend playback.
        self.snapshot
            .pattern_clips
            .iter()
            .map(|clip| self.clip_bounds(clip).1)
            .chain(
                self.plan
                    .samples
                    .values()
                    .map(|sample| self.beat(sample.end)),
            )
            .chain(self.snapshot.automation_clips.iter().flatten().map(|clip| {
                clip.start_beat.to_f64() + clip.duration_beats.map_or(4., |b| b.to_f64())
            }))
            .fold(self.plan.content_end_beat.to_f64().max(16.0), f64::max)
    }
    pub fn clip_bounds(&self, clip: &oxitone_core::wire::PatternClipSpec) -> (f64, f64) {
        let length = self
            .snapshot
            .patterns
            .iter()
            .find(|p| p.id == clip.pattern_id)
            .map_or(0.0, |p| p.length_beats.to_f64());
        let start = clip.start_beat.to_f64();
        let end = clip.last_beat.map_or_else(
            || {
                start
                    + clip
                        .duration_beats
                        .map_or(length * f64::from(clip.loop_count.unwrap_or(1)), |b| {
                            b.to_f64()
                        })
            },
            |b| b.to_f64(),
        );
        (
            self.local_to_global(&clip.track_id, start),
            self.local_to_global(&clip.track_id, end),
        )
    }
    pub fn local_to_global(&self, track: &str, beat: f64) -> f64 {
        self.track_clock(track).to_global(beat)
    }
    pub fn global_to_local(&self, track: &str, beat: f64) -> f64 {
        self.track_clock(track).to_local(beat)
    }
    /// Beat conversions for one Track, resolved once instead of per converted beat.
    pub fn track_clock(&self, track: &str) -> TrackClock<'_> {
        TrackClock {
            tempo: &self.plan.tempo,
            bpm: self
                .snapshot
                .tracks
                .iter()
                .find(|t| t.id == track)
                .and_then(|t| t.tempo),
        }
    }
}

/// A Track's own beats; without a Track tempo they are the global timeline's beats.
#[derive(Clone, Copy)]
pub struct TrackClock<'a> {
    tempo: &'a CompiledTempoMap,
    bpm: Option<f64>,
}
impl TrackClock<'_> {
    pub fn to_global(self, beat: f64) -> f64 {
        match self.bpm {
            Some(bpm) => self.tempo.seconds_to_beat(beat * 60.0 / bpm).to_f64(),
            None => beat,
        }
    }
    pub fn to_local(self, beat: f64) -> f64 {
        match self.bpm {
            Some(bpm) => {
                self.tempo
                    .beat_to_seconds(Beat::from_f64(beat.max(0.0)).unwrap_or(Beat::ZERO))
                    * bpm
                    / 60.0
            }
            None => beat,
        }
    }
}

/// Cumulative native block measurements, sampled with the transport.
#[derive(Clone, Copy, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkerTiming {
    pub blocks: u64,
    pub deadline_misses: u64,
    pub p95_upper_ns: u64,
    pub p99_upper_ns: u64,
    pub max_upper_ns: u64,
    pub buffered_frames: usize,
}

#[derive(Clone, Default)]
pub struct PlaybackStatus {
    pub worker: WorkerTiming,
    pub cursor: u64,
    pub audible: u64,
    pub playing: bool,
    pub load: f64,
    pub xruns: u64,
    pub faults: u64,
    pub fault_nodes: String,
    pub latency: u64,
}

#[derive(Clone)]
pub struct Diagnostic {
    pub code: String,
    pub message: String,
    pub path: Option<String>,
}

pub enum UiEvent {
    Metronome(bool),
    Document(crate::document::wire::DocumentMessage),
    Accepted(Arc<ViewProject>),
    Diagnostic(Diagnostic),
    Status(String),
    Playback(PlaybackStatus),
    Shutdown,
}
