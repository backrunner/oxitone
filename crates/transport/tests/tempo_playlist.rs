//! Regression tests for FL Studio playlist tempo clips, Hold semantics, and horizon search.

use oxitone_core::wire::{
    AutomationClipSpec, AutomationLaneSpec, AutomationPlayback, AutomationPoint,
    AutomationSourceSpec, AutomationTarget, CurveKind, TempoCurve, TempoSegment,
};
use oxitone_core::Beat;
use oxitone_transport::automation::tempo_playlist::PlaylistTempoEval;
use oxitone_transport::{bake_playlist_tempo_lane, beat_horizon_for_seconds, TempoMap};

fn b(num: i64, den: u32) -> Beat {
    Beat::new(num, den).unwrap()
}

fn norm_bpm(bpm: f64) -> f64 {
    (bpm / 20.0).ln() / (999.0_f64 / 20.0).ln()
}

#[test]
fn playlist_tempo_clips_follow_fl_hold_and_keep_base_tempo_before_first_clip() {
    let base_map = vec![TempoSegment {
        start_beat: Beat::ZERO,
        bpm: 100.0,
        curve: Some(TempoCurve::Linear),
    }];
    // Clip ramps from 120 BPM (local beat 0) to 180 BPM (local beat 4) under step/linear points.
    let lane = AutomationLaneSpec {
        id: "auto_tempo".into(),
        target: AutomationTarget {
            scope: None,
            entity_id: "prj_test".into(),
            parameter_id: "tempo".into(),
        },
        source: AutomationSourceSpec::Curve {
            interpolation: CurveKind::Step,
            points: vec![
                AutomationPoint {
                    beat: b(0, 1),
                    value: norm_bpm(120.0),
                    curve: None,
                },
                AutomationPoint {
                    beat: b(2, 1),
                    value: norm_bpm(180.0),
                    curve: None,
                },
            ],
        },
        combine: None,
        loop_spec: None,
        last_beat: None,
        priority: None,
        playback: Some(AutomationPlayback::Playlist),
    };
    let clip1 = AutomationClipSpec {
        id: "acl_1".into(),
        lane_id: "auto_tempo".into(),
        track_id: "trk_tempo".into(),
        start_beat: b(4, 1),
        duration_beats: Some(b(4, 1)),
        source_offset_beats: None,
        enabled: None,
    };
    let clip2 = AutomationClipSpec {
        id: "acl_2".into(),
        lane_id: "auto_tempo".into(),
        track_id: "trk_tempo".into(),
        start_beat: b(12, 1),
        duration_beats: Some(b(4, 1)),
        source_offset_beats: None,
        enabled: None,
    };
    let eval = PlaylistTempoEval::new(&base_map, &lane, &[&clip2, &clip1], 48_000, 0).unwrap();

    // Before first clip -> static project tempo.
    assert!((eval.bpm_at(0.0) - 100.0).abs() < 1e-6);
    assert!((eval.bpm_at(3.99) - 100.0).abs() < 1e-6);
    // Inside clip 1 ([4, 8)) -> local 0..2 is 120, local 2..4 is 180.
    assert!((eval.bpm_at(4.0) - 120.0).abs() < 1e-6);
    assert!((eval.bpm_at(6.0) - 180.0).abs() < 1e-6);
    // Gap [8, 12) holds last value evaluated at clip1's end (180 BPM).
    assert!((eval.bpm_at(8.0) - 180.0).abs() < 1e-6);
    assert!((eval.bpm_at(11.5) - 180.0).abs() < 1e-6);
    // Clip 2 restarts the lane source at beat 12 -> 120 then 180 again, then holds 180 forever.
    assert!((eval.bpm_at(12.0) - 120.0).abs() < 1e-6);
    assert!((eval.bpm_at(14.5) - 180.0).abs() < 1e-6);
    assert!((eval.bpm_at(32.0) - 180.0).abs() < 1e-6);

    let boundaries = eval.boundaries(20.0).unwrap();
    for expected in [4.0, 6.0, 8.0, 12.0, 14.0, 16.0] {
        assert!(
            boundaries.iter().any(|&v| (v - expected).abs() < 1e-9),
            "missing boundary {expected} in {boundaries:?}"
        );
    }

    // A trimmed window starts at source beat 1. Its step is at project beat 5
    // and its end holds source beat 2.5, not beat 1.5.
    let trimmed = AutomationClipSpec {
        source_offset_beats: Some(b(1, 1)),
        duration_beats: Some(b(3, 2)),
        ..clip1
    };
    let eval = PlaylistTempoEval::new(&base_map, &lane, &[&trimmed], 48_000, 0).unwrap();
    assert!((eval.bpm_at(4.99) - 120.0).abs() < 1e-6);
    assert!((eval.bpm_at(5.0) - 180.0).abs() < 1e-6);
    assert!((eval.bpm_at(6.0) - 180.0).abs() < 1e-6);
    assert!(eval.boundaries(8.0).unwrap().contains(&5.0));
}

#[test]
fn incremental_horizon_integrates_past_61_seconds_and_tempo_map_finds_step_frames() {
    // At 60 BPM (1 beat/sec), 90 seconds = 90 beats — well beyond the old 61.5s fixed horizon.
    let beats_at_60 = beat_horizon_for_seconds(0.0, 90.0, |_| 60.0).unwrap();
    assert!((beats_at_60 - 90.0).abs() < 0.05, "got {beats_at_60}");

    // Constant 120 BPM (2 beats/sec) -> 90 seconds = 180 beats.
    let beats_at_120 = beat_horizon_for_seconds(0.0, 90.0, |_| 120.0).unwrap();
    assert!((beats_at_120 - 180.0).abs() < 0.05, "got {beats_at_120}");

    let map = TempoMap::compile(
        &[
            TempoSegment {
                start_beat: b(0, 1),
                bpm: 120.0,
                curve: Some(TempoCurve::Step),
            },
            TempoSegment {
                start_beat: b(4, 1),
                bpm: 240.0,
                curve: Some(TempoCurve::Step),
            },
        ],
        48_000,
    )
    .unwrap();
    let step_frame = map.beat_to_frame(b(4, 1));
    assert_eq!(step_frame, 96_000);
    assert_eq!(map.next_step_frame_after(0), Some(96_000));
    assert_eq!(map.next_step_frame_after(96_000), None);
}

#[test]
fn touching_clips_jump_even_when_their_shared_edge_rounds_apart() {
    let lane = AutomationLaneSpec {
        id: "auto_tempo".into(),
        target: AutomationTarget {
            scope: None,
            entity_id: "prj_test".into(),
            parameter_id: "tempo".into(),
        },
        source: AutomationSourceSpec::Curve {
            interpolation: CurveKind::Step,
            points: vec![
                AutomationPoint {
                    beat: b(0, 1),
                    value: norm_bpm(60.0),
                    curve: None,
                },
                AutomationPoint {
                    beat: b(8, 1),
                    value: norm_bpm(240.0),
                    curve: None,
                },
            ],
        },
        combine: None,
        loop_spec: None,
        last_beat: None,
        priority: None,
        playback: Some(AutomationPlayback::Playlist),
    };
    let clip = |id: &str, start, duration, offset| AutomationClipSpec {
        id: id.into(),
        lane_id: "auto_tempo".into(),
        track_id: "trk_tempo".into(),
        start_beat: start,
        duration_beats: Some(duration),
        source_offset_beats: offset,
        enabled: None,
    };
    // As f64, start + duration of the first clip falls just short of the second clip's start.
    let first = clip("acl_1", b(1, 96), b(4, 96), None);
    let second = clip("acl_2", b(5, 96), b(2, 1), Some(b(8, 1)));
    let base_map = [TempoSegment {
        start_beat: Beat::ZERO,
        bpm: 60.0,
        curve: None,
    }];
    let baked = bake_playlist_tempo_lane(&base_map, &lane, &[&first, &second], 48_000, 0, 2.0, 0.0)
        .unwrap();
    let map = TempoMap::compile(&baked, 48_000).unwrap();
    let edge = 5.0 / 96.0;
    assert!((map.bpm_at_beat(edge) - 240.0).abs() < 1e-6);
    let expected = edge + (2.0 - edge) * 0.25;
    let actual = map.beat_to_seconds(b(2, 1));
    assert!((actual - expected).abs() < 2e-5, "{actual} vs {expected}");
}
