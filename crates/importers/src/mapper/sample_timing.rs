//! Start, length and pitch of sample clips. All three are measured against the Project clock, so
//! they wait for its tempo automation.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use oxitone::ProjectClock;
use oxitone_core::wire::{ProjectSnapshot, SampleClipSpec, SampleRef, TempoSync};
use oxitone_core::{Beat, OxitoneError};

use super::stretched_samples::{pitch_ratio, StretchedSamples};
use crate::diagnostics::DiagnosticCollector;
use crate::ir::{ContentLength, ImportedStretch};

/// Output/input durations the stretcher accepts (0.25 to 4), less a margin for frame rounding.
const STRETCH_RANGE: (f64, f64) = (0.2505, 3.996);

#[derive(Debug, Clone, Copy)]
pub struct SampleTiming {
    /// Seconds of the recording skipped at the start.
    pub trim_seconds: Option<f64>,
    pub stretch: Option<ImportedStretch>,
}

pub(super) fn apply_sample_timings(
    snapshot: &mut ProjectSnapshot,
    timings: &[SampleTiming],
    labels: &mut BTreeMap<String, String>,
    output_dir: &Path,
    diagnostics: &mut DiagnosticCollector,
) -> Result<(), OxitoneError> {
    if timings
        .iter()
        .all(|timing| timing.trim_seconds.is_none() && timing.stretch.is_none())
    {
        return Ok(());
    }
    let clock = oxitone::project_clock(snapshot)?;
    let mut stretched = StretchedSamples::new(&snapshot.samples, output_dir);
    let mut replaced = BTreeSet::new();
    for (clip, timing) in snapshot.sample_clips.iter_mut().zip(timings) {
        let trim = timing.trim_seconds.unwrap_or(0.0);
        let Some(stretch) = timing.stretch else {
            let offset = clock.source_offset(clip.start_beat, trim)?;
            clip.source_offset_beats = Some(offset).filter(|beats| beats.numerator() > 0);
            continue;
        };
        let Some(sample) = snapshot.samples.iter().find(|s| s.id == clip.sample_id) else {
            continue;
        };
        let seconds = sample.frames as f64 / f64::from(sample.sample_rate);
        let length = match stretch.length {
            ContentLength::Beats(beats) => Beat::from_f64(beats)?,
            ContentLength::Native(factor) => clock.beats_for(clip.start_beat, seconds * factor)?,
        };
        if length.numerator() == 0 {
            continue;
        }
        let (sync, cents) = playback(clip, sample, stretch, length, &clock, diagnostics)?;
        replaced.insert(clip.sample_id.clone());
        clip.sample_id = stretched.resolve(sample, length, cents, labels)?;
        clip.tempo_sync = Some(sync);
        // An explicit start keeps the clip a window: without one, its length would set the speed.
        clip.source_offset_beats = Some(Beat::from_f64(trim / seconds * length.to_f64())?);
    }
    snapshot.samples.extend(stretched.into_samples());
    drop_unused(snapshot, &replaced);
    Ok(())
}

/// How the clip follows the tempo, and the transposition left to apply.
fn playback(
    clip: &SampleClipSpec,
    sample: &SampleRef,
    stretch: ImportedStretch,
    length: Beat,
    clock: &ProjectClock,
    diagnostics: &mut DiagnosticCollector,
) -> Result<(TempoSync, i32), OxitoneError> {
    if stretch.resample {
        return Ok((TempoSync::Repitch, 0));
    }
    let start = clip.start_beat.to_f64();
    let end = start + clip.duration_beats.unwrap_or(length).to_f64();
    let (slowest, fastest) = clock.bpm_range(start, end);
    let seconds = sample.frames as f64 / f64::from(sample.sample_rate);
    let played = seconds / pitch_ratio(stretch.pitch_cents);
    let ratio = |bpm: f64| length.to_f64() * 60.0 / (bpm * played);
    if ratio(fastest) >= STRETCH_RANGE.0 && ratio(slowest) <= STRETCH_RANGE.1 {
        return Ok((TempoSync::Stretch, stretch.pitch_cents));
    }
    diagnostics.warn(
        "IMPORT_STRETCH_OUT_OF_RANGE",
        format!(
            "audio clip at beat {} is stretched to {:.0}% of its length; Oxitone stretches to 25-400%, so it plays at changed pitch instead",
            start,
            100.0 * ratio(slowest)
        ),
        Some(format!("sampleClips[{}]", clip.id)),
    );
    Ok((TempoSync::Repitch, 0))
}

/// Drop originals that only their stretched versions replaced.
fn drop_unused(snapshot: &mut ProjectSnapshot, replaced: &BTreeSet<String>) {
    let used: BTreeSet<&String> = snapshot
        .sample_clips
        .iter()
        .map(|clip| &clip.sample_id)
        .chain(
            snapshot
                .channels
                .iter()
                .filter_map(|channel| channel.instrument.resources.as_ref())
                .flat_map(BTreeMap::values),
        )
        .collect();
    snapshot
        .samples
        .retain(|sample| !replaced.contains(&sample.id) || used.contains(&sample.id));
}
