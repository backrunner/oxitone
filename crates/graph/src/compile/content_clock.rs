//! Beat/second conversions for sample clip lengths. The compiled Track clock and the
//! tempo source that exists before its bake share one clip-length implementation.
use oxitone_core::error::OxitoneError;
use oxitone_core::wire::{LoopSpec, SampleClipSpec};
use oxitone_core::Beat;
use oxitone_transport::{
    beat_horizon_for_seconds, seconds_between_beats, TempoCurveSource, TrackClock,
};

pub(super) trait ContentClock {
    /// Beats that pass in `seconds` from `start`.
    fn beats_for(&self, start: Beat, seconds: f64) -> Result<f64, OxitoneError>;
    /// Seconds that pass in `beats` from `start`.
    fn seconds_for(&self, start: Beat, beats: f64) -> Result<f64, OxitoneError>;
}

impl ContentClock for TrackClock<'_> {
    fn beats_for(&self, start: Beat, seconds: f64) -> Result<f64, OxitoneError> {
        Ok(self.duration_beats(start, seconds))
    }
    fn seconds_for(&self, start: Beat, beats: f64) -> Result<f64, OxitoneError> {
        let end = start.checked_add(Beat::from_f64(beats)?)?;
        Ok(self.seconds(end) - self.seconds(start))
    }
}

/// An unbaked tempo lane, integrated on the bake grid to size the bake itself.
pub(super) struct SourceClock<'a>(pub &'a TempoCurveSource);

impl ContentClock for SourceClock<'_> {
    fn beats_for(&self, start: Beat, seconds: f64) -> Result<f64, OxitoneError> {
        let start = start.to_f64();
        Ok(beat_horizon_for_seconds(start, seconds, |b| self.0.bpm_at(b))? - start)
    }
    fn seconds_for(&self, start: Beat, beats: f64) -> Result<f64, OxitoneError> {
        let start = start.to_f64();
        seconds_between_beats(start, start + beats, |b| self.0.bpm_at(b))
    }
}

/// Loop layout of an unsynced clip without a declared musical length. Its content runs at a
/// fixed rate, so every beat position is measured in seconds: a tempo change inside the clip
/// moves the beats, never the audio.
pub(super) struct NativeLoop {
    /// Loop region in content seconds.
    pub region: (f64, f64),
    /// Clip-relative beat where a counted loop releases.
    pub until_beats: Option<f64>,
    pub duration_beats: f64,
}

impl NativeLoop {
    pub fn resolve(
        clip: &SampleClipSpec,
        spec: &LoopSpec,
        content_seconds: f64,
        rate: f64,
        clock: &impl ContentClock,
    ) -> Result<Self, OxitoneError> {
        let at = clip.start_beat;
        let first = spec.start_beat.unwrap_or(Beat::ZERO).to_f64();
        let start = clock.seconds_for(at, first)?;
        let end = clock.seconds_for(at, first + spec.length_beats.to_f64())?;
        let tail = (content_seconds - end).max(0.0);
        let mut until_beats = None;
        let duration_beats = match (spec.count, spec.last_beat) {
            (Some(count), _) => {
                let released = (start + (end - start) * f64::from(count)) / rate;
                until_beats = Some(clock.beats_for(at, released)?);
                clock.beats_for(at, released + tail / rate)?
            }
            (None, Some(last)) if last.to_f64() > at.to_f64() => {
                last.to_f64() - at.to_f64() + clock.beats_for(last, tail / rate)?
            }
            _ => clock.beats_for(at, content_seconds / rate)?,
        };
        Ok(Self {
            region: (start, end),
            until_beats,
            duration_beats,
        })
    }
}
