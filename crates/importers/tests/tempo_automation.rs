//! FL Studio tempo automation: imported clips must play at the BPM FL plays them at.

#[allow(dead_code)]
mod common;

use common::clips_flp::{close, flp, import, seconds, Clip};
use oxitone_core::wire::ProjectSnapshot;
use oxitone_importers::flp::automation::pack_mixer_param;
use oxitone_importers::flp::event_ids::*;

/// Mean BPM over a short window around `beat`.
fn bpm_at(snapshot: &ProjectSnapshot, beat: f64) -> f64 {
    60.0 * 0.03125 / seconds(snapshot, beat, beat + 0.03125)
}

/// Time a BPM-linear ramp takes.
fn ramp_seconds(from: f64, to: f64, beats: f64) -> f64 {
    60.0 * beats / (to - from) * (to / from).ln()
}

#[test]
fn clip_range_sets_the_bpm() {
    // A real FL 20 clip: 0.5 between 60 and 180 BPM is the project's 120 BPM.
    let flat = Clip::tempo(&[(0.0, 0.5, 0.0, 0), (4.0, 0.5, 0.0, 0)], &[(0, 384, None)]);
    let (snapshot, _) = import(&flp(120.0, None, &[flat]));
    close(bpm_at(&snapshot, 1.0), 120.0, 0.001);

    // Turning the knobs re-ranges the same curve: 100 and 200 BPM.
    let mut narrowed = Clip::tempo(&[(0.0, 0.5, 0.0, 0), (4.0, 0.5, 0.0, 0)], &[(0, 384, None)]);
    narrowed.range = Some((2250, 4750));
    let (snapshot, _) = import(&flp(120.0, None, &[narrowed]));
    close(bpm_at(&snapshot, 1.0), 150.0, 0.001);

    // MIN above MAX flips the curve.
    let mut flipped = Clip::tempo(&[(0.0, 0.0, 0.0, 0), (4.0, 0.0, 0.0, 0)], &[(0, 384, None)]);
    flipped.range = Some((4250, 1250));
    let (snapshot, _) = import(&flp(120.0, None, &[flipped]));
    close(bpm_at(&snapshot, 1.0), 180.0, 0.001);

    // Without stored knobs the clip spans the whole 10..522 BPM control.
    let mut full = Clip::tempo(&[(0.0, 0.5, 0.0, 0), (4.0, 0.5, 0.0, 0)], &[(0, 384, None)]);
    full.range = None;
    let (snapshot, _) = import(&flp(120.0, None, &[full]));
    close(bpm_at(&snapshot, 1.0), 266.0, 0.001);
}

#[test]
fn ramps_stay_linear_in_bpm_through_every_point() {
    let clip = Clip::tempo(
        &[(0.0, 0.0, 0.0, 0), (8.0, 1.0, 0.0, 0), (4.0, 0.25, 0.0, 0)],
        &[(0, 1152, None)],
    );
    let (snapshot, _) = import(&flp(120.0, None, &[clip]));
    close(
        seconds(&snapshot, 0.0, 4.0),
        ramp_seconds(60.0, 120.0, 4.0),
        2e-4,
    );
    close(
        seconds(&snapshot, 4.0, 8.0),
        ramp_seconds(120.0, 180.0, 4.0),
        2e-4,
    );
    close(
        seconds(&snapshot, 8.0, 12.0),
        ramp_seconds(180.0, 90.0, 4.0),
        2e-4,
    );
    close(bpm_at(&snapshot, 20.0), 90.0, 0.001);
}

#[test]
fn hold_and_tension_shape_the_segment_before_their_point() {
    let clip = Clip::tempo(
        &[
            (0.0, 0.0, 0.0, 0),
            (4.0, 0.5, 0.0, 2),
            (4.0, 1.0, 0.0, 0),
            (4.0, 0.0, 0.0, 0),
            (4.0, 1.0, 0.5, 0),
            (0.5, 0.0, 0.0, 0),
            (4.0, 1.0, -0.5, 0),
        ],
        &[(0, 1968, None)],
    );
    let (snapshot, _) = import(&flp(120.0, None, &[clip]));
    // Hold: 60 BPM until beat 4, then a plain ramp from 120 to 180.
    close(seconds(&snapshot, 0.0, 4.0), 4.0, 1e-3);
    close(
        seconds(&snapshot, 4.0, 8.0),
        ramp_seconds(120.0, 180.0, 4.0),
        2e-4,
    );
    // Positive tension rises early, negative tension rises late.
    assert!(bpm_at(&snapshot, 14.0) > 130.0);
    assert!(bpm_at(&snapshot, 18.5) < 110.0);
}

#[test]
fn points_on_one_beat_make_a_jump() {
    let clip = Clip::tempo(
        &[
            (0.0, 0.25, 0.0, 0),
            (4.0, 0.25, 0.0, 0),
            (0.0, 1.0, 0.0, 0),
            (4.0, 1.0, 0.0, 0),
        ],
        &[(0, 768, None)],
    );
    let (snapshot, _) = import(&flp(120.0, None, &[clip]));
    close(seconds(&snapshot, 0.0, 4.0), 4.0 * 60.0 / 90.0, 1e-3);
    close(seconds(&snapshot, 4.0, 8.0), 4.0 * 60.0 / 180.0, 1e-3);
}

#[test]
fn every_tempo_clip_channel_is_imported() {
    let first = Clip::tempo(
        &[(0.0, 0.0, 0.0, 0), (4.0, 0.5, 0.0, 0)],
        &[(0, 576, None), (2304, 384, None)],
    );
    let second = Clip::tempo(
        &[(0.0, 1.0, 0.0, 0), (2.0, 0.75, 0.0, 0)],
        &[(1152, 384, None)],
    );
    let (snapshot, report) = import(&flp(120.0, None, &[first, second]));
    assert!(report
        .diagnostics
        .iter()
        .all(|d| !d.code.starts_with("IMPORT_TEMPO")));
    close(
        seconds(&snapshot, 0.0, 4.0),
        ramp_seconds(60.0, 120.0, 4.0),
        2e-4,
    );
    close(bpm_at(&snapshot, 5.5), 120.0, 0.001);
    close(bpm_at(&snapshot, 10.0), 120.0, 0.001);
    close(
        seconds(&snapshot, 12.0, 14.0),
        ramp_seconds(180.0, 150.0, 2.0),
        2e-4,
    );
    close(bpm_at(&snapshot, 20.0), 150.0, 0.001);
    close(
        seconds(&snapshot, 24.0, 28.0),
        ramp_seconds(60.0, 120.0, 4.0),
        2e-4,
    );
}

#[test]
fn trimmed_clips_start_inside_their_curve() {
    let clip = Clip::tempo(
        &[(0.0, 0.0, 0.0, 0), (8.0, 1.0, 0.0, 0)],
        &[(0, 192, Some(4.0))],
    );
    let (snapshot, _) = import(&flp(120.0, None, &[clip]));
    close(
        seconds(&snapshot, 0.0, 2.0),
        ramp_seconds(120.0, 150.0, 2.0),
        2e-4,
    );
    close(bpm_at(&snapshot, 4.0), 150.0, 0.01);
}

#[test]
fn the_song_starts_at_the_initial_tempo() {
    let late = || {
        Clip::tempo(
            &[(0.0, 0.25, 0.0, 0), (4.0, 1.0, 0.0, 0)],
            &[(384, 384, None)],
        )
    };
    let (snapshot, _) = import(&flp(180.0, Some(120.0), &[late()]));
    close(seconds(&snapshot, 0.0, 4.0), 2.0, 1e-6);

    // Without tempo clips the saved knob is the tempo.
    let (snapshot, _) = import(&flp(115.0, Some(130.0), &[]));
    close(bpm_at(&snapshot, 0.0), 115.0, 1e-6);
}

#[test]
fn tempos_below_the_supported_range_are_clamped_and_reported() {
    let mut clip = Clip::tempo(&[(0.0, 0.0, 0.0, 0), (8.0, 1.0, 0.0, 0)], &[(0, 768, None)]);
    clip.range = Some((0, 2250));
    let (snapshot, report) = import(&flp(120.0, None, &[clip]));
    // 10..100 BPM over eight beats passes 20 BPM after 8/9 of a beat.
    let crossing = 8.0 / 9.0;
    close(bpm_at(&snapshot, 0.0), 20.0, 0.001);
    close(
        seconds(&snapshot, 0.0, 8.0),
        crossing * 3.0 + ramp_seconds(20.0, 100.0, 8.0 - crossing),
        0.01,
    );
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.code == "IMPORT_TEMPO_CLAMPED"));
}

#[test]
fn clip_range_applies_to_other_targets() {
    let clip = Clip {
        points: vec![(0.0, 0.0, 0.0, 0), (4.0, 1.0, 0.5, 0)],
        range: Some((3200, 9600)),
        placements: vec![(0, 384, None)],
        target: pack_mixer_param(MIXER_HI_BASE_FL20, 0, 0, MIXER_LO_PAN),
    };
    let (snapshot, _) = import(&flp(120.0, None, &[clip]));
    let source = serde_json::to_value(&snapshot.automation[0].source).unwrap();
    close(source["points"][0]["value"].as_f64().unwrap(), 0.25, 1e-9);
    close(source["points"][1]["value"].as_f64().unwrap(), 0.75, 1e-9);
    // Bezier handles are absolute values, so they must lie inside the segment as well.
    for handle in ["out", "in"] {
        let value = source["points"][0]["curve"][handle][1].as_f64().unwrap();
        assert!((0.25..=0.75).contains(&value), "{handle} handle at {value}");
    }
}
