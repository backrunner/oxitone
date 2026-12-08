//! Sample clip playback plans (02-domain-spec.md §Sample/§tempoSync,
//! 03-audio-runtime-spec.md §Sample player). Beat-domain lengths, content
//! lengths, loop regions and the stretch-ratio range check are resolved here
//! so the runtime player only executes precomputed data.

use std::sync::Arc;

use oxitone_core::beat::Beat;
use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{FadeSpec, ResampleQuality, SampleClipSpec, SampleRef, TempoSync};
use oxitone_samples::PreparedSample;
use oxitone_transport::tempo::CompiledTempoMap;
use oxitone_transport::TrackClock;

/// The only Phase 1 stretch algorithm (02-domain-spec.md §tempoSync).
pub const WSOLA_V1: &str = "wsola-v1";

/// Content loop region in prepared-sample frames plus the clip-timeline
/// frame at which looping stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipLoop {
    /// Loop region `[start_frame, end_frame)` in prepared (content) frames.
    pub start_frame: u64,
    pub end_frame: u64,
    /// Absolute clip-timeline frame where looping ends (playback continues
    /// one-shot past it until the clip end).
    pub until_frame: u64,
}

/// Fully resolved sample clip plan (sorted by clip ID in the plan).
pub struct SampleClipPlan {
    pub id: String,
    /// Owning channel indices (`RenderPlan::channels`); empty for clips on
    /// disabled tracks.
    pub channels: Vec<usize>,
    pub sample: Arc<PreparedSample>,
    pub start_beat: Beat,
    pub duration_beats: Beat,
    /// Clip window on the sample-frame timeline `[start_frame, end_frame)`.
    pub start_frame: u64,
    pub end_frame: u64,
    /// Non-destructive source window offset in clip beats and rendered frames.
    pub source_offset_beats: Beat,
    pub source_offset_frames: u64,
    pub origin_frame: u64,
    /// Declared or tempo-derived musical length of the prepared content.
    pub content_beats: f64,
    /// Beat length mapped to one full traversal of `sample.frames()` under `Stretch`/`Repitch`.
    pub unit_beats: f64,
    pub gain: f32,
    pub pan: f32,
    pub rate: f64,
    pub initial_tone: f32,
    pub tempo_sync: TempoSync,
    /// Static local Track BPM; beat fields remain in that Track's domain.
    pub track_tempo: Option<f64>,
    pub loop_region: Option<ClipLoop>,
    pub crossfade: Option<FadeSpec>,
    pub resample_quality: ResampleQuality,
    pub enabled: bool,
}

fn resolve_clip_duration_from_parts(
    clip: &SampleClipSpec,
    content_frames: u64,
    sample_rate: u32,
    musical: Option<Beat>,
    clock: TrackClock<'_>,
) -> f64 {
    if let Some(duration) = clip.duration_beats {
        return duration.to_f64();
    }
    let content_beats =
        content_beats_fallback(musical, content_frames, sample_rate, clip.start_beat, clock);
    let tempo_sync = clip.tempo_sync.unwrap_or(TempoSync::Off);
    let rate = if tempo_sync == TempoSync::Off {
        clip.rate.unwrap_or(1.0).max(1e-9)
    } else {
        1.0
    };
    let base_beats = if tempo_sync == TempoSync::Off && musical.is_none() {
        let seconds = content_frames as f64 / (f64::from(sample_rate.max(1)) * rate);
        clock.duration_beats(clip.start_beat, seconds)
    } else {
        content_beats / rate
    };
    let Some(loop_spec) = &clip.loop_spec else {
        return base_beats;
    };
    let loop_start = loop_spec.start_beat.unwrap_or(Beat::ZERO).to_f64();
    let loop_len = loop_spec.length_beats.to_f64();
    let tail = (content_beats - (loop_start + loop_len)).max(0.0);
    if let Some(count) = loop_spec.count {
        let played = loop_start + loop_len * f64::from(count) + tail;
        if tempo_sync == TempoSync::Off {
            base_beats * (played / content_beats.max(1e-9))
        } else {
            played
        }
    } else if let Some(last) = loop_spec.last_beat {
        let until_rel = (last.to_f64() - clip.start_beat.to_f64()).max(0.0);
        if until_rel > 0.0 {
            until_rel + tail / rate
        } else {
            base_beats
        }
    } else {
        base_beats
    }
}

/// Clip beat length: explicit `durationBeats`, otherwise derived from content,
/// `Off` rate, and optional `loop` count / `lastBeat`.
pub(crate) fn resolve_duration(
    clip: &SampleClipSpec,
    sample: &SampleRef,
    clock: TrackClock<'_>,
) -> f64 {
    let trimmed_frames = sample
        .edits
        .as_ref()
        .and_then(|e| e.end_frame)
        .unwrap_or(sample.frames)
        .saturating_sub(
            sample
                .edits
                .as_ref()
                .and_then(|e| e.start_frame)
                .unwrap_or(0),
        );
    resolve_clip_duration_from_parts(
        clip,
        trimmed_frames,
        sample.sample_rate,
        sample.musical_length_beats,
        clock,
    )
}

/// Content beats when `musicalLengthBeats` is missing: integrate the effective
/// clock over the content's full seconds span (02-domain-spec.md §Sample).
fn content_beats_fallback(
    musical: Option<Beat>,
    frames: u64,
    sample_rate: u32,
    start_beat: Beat,
    clock: TrackClock<'_>,
) -> f64 {
    if let Some(musical) = musical {
        return musical.to_f64();
    }
    let seconds = frames as f64 / f64::from(sample_rate.max(1));
    clock.duration_beats(start_beat, seconds)
}

/// WSOLA output/input duration ratio at `bpm` for this clip.
pub(crate) fn stretch_ratio(
    unit_beats: f64,
    content_frames: u64,
    sample_rate: u32,
    bpm: f64,
) -> f64 {
    unit_beats * 60.0 * f64::from(sample_rate) / (content_frames as f64 * bpm)
}

/// Resolve `clip` into a playback plan. Stretch clips validate the ratio
/// range over the clip's BPM span (`SampleStretchRange`).
pub(crate) fn plan_sample_clip(
    clip: &SampleClipSpec,
    sample_ref: &SampleRef,
    sample: Arc<PreparedSample>,
    channels: Vec<usize>,
    tempo: &CompiledTempoMap,
    track_tempo: Option<f64>,
    resample_quality: ResampleQuality,
) -> Result<SampleClipPlan, OxitoneError> {
    let clock = TrackClock::new(tempo, track_tempo)?;
    let path = |field: &str| format!("$.sampleClips[{}].{field}", clip.id);
    let tempo_sync = clip.tempo_sync.unwrap_or(TempoSync::Off);
    if tempo_sync == TempoSync::Stretch
        && clip.stretch_algorithm.as_deref().unwrap_or(WSOLA_V1) != WSOLA_V1
    {
        return Err(OxitoneError::with_path(
            codes::INVALID_PROJECT,
            format!(
                "unknown stretchAlgorithm {:?}; only {WSOLA_V1:?} is supported",
                clip.stretch_algorithm
            ),
            path("stretchAlgorithm"),
        ));
    }

    let content_frames = sample.frames();
    let content_beats = content_beats_fallback(
        sample.musical_length_beats,
        content_frames,
        sample.sample_rate,
        clip.start_beat,
        clock,
    );
    let resolved = resolve_clip_duration_from_parts(
        clip,
        content_frames,
        sample.sample_rate,
        sample.musical_length_beats,
        clock,
    );
    let duration = clip.duration_beats.unwrap_or(Beat::from_f64(resolved)?);
    let unit_beats = if clip.loop_spec.is_some() || clip.source_offset_beats.is_some() {
        content_beats
    } else {
        duration.to_f64()
    };
    let start_frame = clock.frame(clip.start_beat);
    let end_beat = clip.start_beat.checked_add(duration)?;
    let end_frame = clock.frame(end_beat);
    let source_offset_beats = clip.source_offset_beats.unwrap_or(Beat::ZERO);
    let (origin_frame, source_offset_frames) = if source_offset_beats == Beat::ZERO {
        (start_frame, 0)
    } else if !oxitone_transport::beat_cmp(clip.start_beat, source_offset_beats).is_lt() {
        let origin_beat = clip.start_beat.checked_sub(source_offset_beats)?;
        let origin = clock.frame(origin_beat);
        (origin, start_frame.saturating_sub(origin))
    } else {
        let off_frames = clock.frame(source_offset_beats);
        (start_frame.saturating_sub(off_frames), off_frames)
    };

    if tempo_sync == TempoSync::Stretch {
        if content_frames == 0 {
            return Err(OxitoneError::with_path(
                codes::SAMPLE_STRETCH_RANGE,
                "stretch clip has empty content",
                path("sampleId"),
            ));
        }
        let (lo, hi) = clock.bpm_range(clip.start_beat, end_beat);
        let min_ratio = stretch_ratio(unit_beats, content_frames, sample.sample_rate, hi.max(1e-9));
        let max_ratio = stretch_ratio(unit_beats, content_frames, sample.sample_rate, lo.max(1e-9));
        if min_ratio < 0.25 || max_ratio > 4.0 {
            return Err(OxitoneError::with_path(
                codes::SAMPLE_STRETCH_RANGE,
                format!(
                    "stretch ratio {min_ratio:.3}..={max_ratio:.3} over the clip's tempo span is outside 0.25..=4"
                ),
                path("tempoSync"),
            ));
        }
    }

    let loop_region = match &clip.loop_spec {
        Some(loop_spec) => {
            let loop_start = loop_spec.start_beat.unwrap_or(Beat::ZERO).to_f64();
            let loop_len = loop_spec.length_beats.to_f64();
            let content_scale = content_beats.max(1e-9);
            let to_content = |beat_offset: f64| -> u64 {
                ((beat_offset / content_scale) * content_frames as f64)
                    .floor()
                    .clamp(0.0, content_frames as f64) as u64
            };
            let start = to_content(loop_start);
            let end = to_content(loop_start + loop_len).max(start);
            let off_scale = if tempo_sync == TempoSync::Off {
                1.0 / clip.rate.unwrap_or(1.0).max(1e-9)
            } else {
                1.0
            };
            let until_beat = match (loop_spec.count, loop_spec.last_beat) {
                (Some(count), None) => {
                    let scale = (unit_beats.max(1e-9) / content_scale) * off_scale;
                    clip.start_beat.to_f64() + (loop_start + loop_len * f64::from(count)) * scale
                }
                (None, Some(last)) => last.to_f64(),
                _ => f64::INFINITY,
            };
            let until_frame = if until_beat.is_finite() {
                clock
                    .frame(Beat::from_f64(until_beat.max(0.0))?)
                    .min(end_frame)
            } else {
                end_frame
            };
            (end > start).then_some(ClipLoop {
                start_frame: start,
                end_frame: end,
                until_frame,
            })
        }
        None => None,
    };

    Ok(SampleClipPlan {
        id: clip.id.clone(),
        channels,
        sample,
        start_beat: clip.start_beat,
        duration_beats: duration,
        start_frame,
        end_frame,
        source_offset_beats,
        source_offset_frames,
        origin_frame,
        content_beats,
        unit_beats,
        gain: clip.gain.unwrap_or(1.0) as f32,
        pan: clip.pan.unwrap_or(0.0) as f32,
        rate: clip.rate.unwrap_or(1.0),
        initial_tone: sample_ref
            .edits
            .as_ref()
            .and_then(|e| e.tone)
            .unwrap_or(0.0) as f32,
        tempo_sync,
        track_tempo,
        loop_region,
        crossfade: sample_ref.edits.as_ref().and_then(|e| e.crossfade.clone()),
        resample_quality,
        enabled: clip.enabled != Some(false),
    })
}
