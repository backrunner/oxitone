//! Clips placed off the beat at a tempo that gives their seconds no simple fraction of a beat.
use oxitone_core::Beat;

use super::*;

const BPM: f64 = 137.21;

/// One second of clicks every quarter second, starting a third of a beat in, without a duration.
fn offbeat_clip(name: &str) -> oxitone_core::wire::ProjectSnapshot {
    let mut snapshot = clip_snapshot(&out_dir(name), TempoSync::Off);
    snapshot.tempo_map.truncate(1);
    snapshot.tempo_map[0].bpm = BPM;
    let clicks = click_train(SR, SR / 4);
    snapshot.samples[0] = sample_asset(&out_dir(name), "smp_clicks", &clicks, (8, 1));
    snapshot.samples[0].musical_length_beats = None;
    snapshot.sample_clips[0].start_beat = beat(1, 3);
    snapshot.sample_clips[0].duration_beats = None;
    snapshot
}

fn frames(seconds: f64) -> usize {
    (seconds * SR as f64).round() as usize
}

#[test]
fn a_clip_with_its_own_length_starts_off_the_beat() {
    let (left, _, latency) = render_frames(&offbeat_clip("clip-offbeat"), 2 * SR);
    let start = 60.0 / BPM / 3.0;
    let expected: Vec<usize> = (0..4)
        .map(|click| frames(start + 0.25 * f64::from(click)) + latency as usize)
        .collect();
    assert_onsets_match(&left, &expected, 2, "offbeat");
}

#[test]
fn a_finely_trimmed_clip_starts_off_the_beat() {
    let mut snapshot = offbeat_clip("clip-offbeat-trim");
    // A tenth of a second into the sample, so the next click is 0.15 s away.
    snapshot.sample_clips[0].start_beat = beat(4, 3);
    snapshot.sample_clips[0].source_offset_beats = Some(Beat::from_f64(0.1 * BPM / 60.0).unwrap());
    let (left, _, latency) = render_frames(&snapshot, 2 * SR);
    let start = 4.0 * 60.0 / BPM / 3.0;
    let expected: Vec<usize> = (0..3)
        .map(|click| frames(start + 0.15 + 0.25 * f64::from(click)) + latency as usize)
        .collect();
    assert_onsets_match(&left, &expected, 2, "offbeat trim");
}
