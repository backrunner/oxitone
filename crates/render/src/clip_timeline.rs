//! Project-clock mapping for a clip's frames, including the part trimmed off its start.
use oxitone_transport::tempo::CompiledTempoMap;

/// Maps frames since the clip's source origin to the project clock. Frames before the window
/// are fast-forwarded: they normally sit right before it, or, when the trimmed part would
/// start before beat 0, they borrow the same number of beats from the project start.
#[derive(Clone, Copy)]
pub(super) struct ClipTimeline {
    pub origin_frame: u64,
    pub source_offset: u64,
    pub start_frame: u64,
}

impl ClipTimeline {
    pub fn project_frame(self, rel: u64) -> u64 {
        if rel < self.source_offset {
            self.origin_frame + rel
        } else {
            self.start_frame + (rel - self.source_offset)
        }
    }

    /// Project beats that pass over `frames` clip frames from `rel`.
    pub fn beats(self, rel: u64, frames: u64, tempo: &CompiledTempoMap) -> f64 {
        let span = |from: u64, frames: u64| {
            tempo.frame_to_beat_f64(from + frames) - tempo.frame_to_beat_f64(from)
        };
        let lead = self.source_offset.saturating_sub(rel).min(frames);
        let joined = self.origin_frame + self.source_offset == self.start_frame;
        if joined || lead == 0 || lead == frames {
            span(self.project_frame(rel), frames)
        } else {
            span(self.origin_frame + rel, lead) + span(self.start_frame, frames - lead)
        }
    }
}

/// Everything a WSOLA grain needs to turn its project beats into a stretch ratio.
#[derive(Clone, Copy)]
pub(super) struct GrainClock<'a> {
    pub timeline: ClipTimeline,
    pub tempo: &'a CompiledTempoMap,
    pub track_tempo: Option<f64>,
    pub sample_rate: u32,
    pub unit_beats: f64,
    pub content_frames: u64,
}

impl GrainClock<'_> {
    pub fn ratio(self, rel: u64, hop_frames: usize) -> f64 {
        let hop = hop_frames.max(1) as f64;
        let beats = self.track_tempo.map_or_else(
            || {
                self.timeline
                    .beats(rel, hop_frames as u64, self.tempo)
                    .max(1e-9)
            },
            |bpm| hop * bpm / (60.0 * f64::from(self.sample_rate.max(1))),
        );
        (hop * self.unit_beats) / (self.content_frames.max(1) as f64 * beats)
    }
}
