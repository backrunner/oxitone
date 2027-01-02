//! Sample clip beat lengths (02-domain-spec.md §Sample/§tempoSync), for the compiled clock
//! and for the horizon that sizes a tempo bake.
use oxitone_core::error::OxitoneError;
use oxitone_core::wire::{SampleClipSpec, SampleRef, TempoSync};
use oxitone_core::Beat;

use super::content_clock::{ContentClock, NativeLoop};

pub(super) fn resolve_clip_duration_from_parts(
    clip: &SampleClipSpec,
    content_frames: u64,
    sample_rate: u32,
    musical: Option<Beat>,
    clock: &impl ContentClock,
) -> Result<f64, OxitoneError> {
    if let Some(duration) = clip.duration_beats {
        return Ok(duration.to_f64());
    }
    let tempo_sync = clip.tempo_sync.unwrap_or(TempoSync::Off);
    let rate = native_rate(clip);
    let sample_rate = f64::from(sample_rate.max(1));
    if tempo_sync == TempoSync::Off && musical.is_none() {
        return match &clip.loop_spec {
            Some(spec) => {
                let seconds = content_frames as f64 / sample_rate;
                Ok(NativeLoop::resolve(clip, spec, seconds, rate, clock)?.duration_beats)
            }
            None => clock.beats_for(
                clip.start_beat,
                content_frames as f64 / (sample_rate * rate),
            ),
        };
    }
    let content_beats = content_beats_fallback(
        musical,
        content_frames as f64 / sample_rate,
        clip.start_beat,
        clock,
    )?;
    let base_beats = content_beats / rate;
    let Some(loop_spec) = &clip.loop_spec else {
        return Ok(base_beats);
    };
    let loop_start = loop_spec.start_beat.unwrap_or(Beat::ZERO).to_f64();
    let loop_len = loop_spec.length_beats.to_f64();
    let tail = (content_beats - (loop_start + loop_len)).max(0.0);
    Ok(if let Some(count) = loop_spec.count {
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
    })
}

/// Clip `rate` where it changes the native playback speed; synced clips fit their beats.
pub(super) fn native_rate(clip: &SampleClipSpec) -> f64 {
    if clip.tempo_sync.unwrap_or(TempoSync::Off) == TempoSync::Off {
        clip.rate.unwrap_or(1.0).max(1e-9)
    } else {
        1.0
    }
}

/// Clip beat length: explicit `durationBeats`, otherwise derived from content,
/// `Off` rate, and optional `loop` count / `lastBeat`.
pub(super) fn resolve_duration(
    clip: &SampleClipSpec,
    sample: &SampleRef,
    clock: &impl ContentClock,
) -> Result<f64, OxitoneError> {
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
pub(super) fn content_beats_fallback(
    musical: Option<Beat>,
    seconds: f64,
    start_beat: Beat,
    clock: &impl ContentClock,
) -> Result<f64, OxitoneError> {
    match musical {
        Some(musical) => Ok(musical.to_f64()),
        None => clock.beats_for(start_beat, seconds),
    }
}
