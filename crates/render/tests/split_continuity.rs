//! Verify non-destructive `source_offset_beats` split continuity across
//! probabilistic pattern clips (`oxitone-random-v2`), automation clips, and
//! sample clips (`off`, `repitch`, and `stretch`).

mod common;

use common::*;
use oxitone_core::wire::{
    AutomationClipSpec, AutomationLaneSpec, AutomationPlayback, AutomationPoint,
    AutomationSourceSpec, AutomationTarget, CurveKind, TempoSync,
};

const SR: usize = 48_000;
const BEAT: usize = SR / 2; // 120 BPM -> 24,000 frames / beat

#[test]
fn probabilistic_pattern_split_is_bit_identical() {
    let mut unsplit = base_snapshot();
    unsplit.seed = 42;
    unsplit
        .tracks
        .push(track("trk_main", &["chn_main"], &["pcl_0001"], &[]));
    unsplit
        .channels
        .push(channel("chn_main", "mix_main", wavetable_ref(&[]), vec![]));
    unsplit
        .mixer_channels
        .push(mixer_channel("mix_main", vec![], vec![]));

    let mut notes = Vec::new();
    for (i, pitch) in [60u8, 64, 67, 72].into_iter().enumerate() {
        let mut n = note(pitch, (i as i64, 1), (1, 2), 0.8);
        n.chance = Some(0.5);
        n.origin_key = Some(format!("origin-{i}"));
        notes.push(n);
    }
    unsplit.patterns.push(pattern("pat_prob", (4, 1), notes));
    let mut clip = pattern_clip("pcl_0001", "pat_prob", "trk_main", (0, 1), (8, 1));
    clip.probability = Some(0.8);
    clip.source_seed = Some(0);
    unsplit.pattern_clips.push(clip);

    let mut split = unsplit.clone();
    split.tracks[0].pattern_clip_ids = vec!["pcl_0001".into(), "pcl_0002".into()];
    split.pattern_clips[0].duration_beats = Some(beat(3, 1));
    let mut right = pattern_clip("pcl_0002", "pat_prob", "trk_main", (3, 1), (5, 1));
    right.source_offset_beats = Some(beat(3, 1));
    right.probability = Some(0.8);
    right.source_seed = Some(0);
    split.pattern_clips.push(right);

    let (l1, r1, _) = render_frames(&unsplit, 8 * BEAT);
    let (l2, r2, _) = render_frames(&split, 8 * BEAT);
    assert_eq!(l1, l2, "left channel must be bit-identical across split");
    assert_eq!(r1, r2, "right channel must be bit-identical across split");
}

#[test]
fn automation_clip_split_is_bit_identical() {
    let mut unsplit = base_snapshot();
    unsplit
        .tracks
        .push(track("trk_main", &["chn_main"], &["pcl_0001"], &[]));
    unsplit
        .channels
        .push(channel("chn_main", "mix_main", wavetable_ref(&[]), vec![]));
    unsplit
        .mixer_channels
        .push(mixer_channel("mix_main", vec![], vec![]));
    unsplit.patterns.push(pattern(
        "pat_hold",
        (8, 1),
        vec![note(60, (0, 1), (8, 1), 0.9)],
    ));
    unsplit.pattern_clips.push(pattern_clip(
        "pcl_0001",
        "pat_hold",
        "trk_main",
        (0, 1),
        (8, 1),
    ));
    unsplit.automation.push(AutomationLaneSpec {
        id: "auto_level".into(),
        target: AutomationTarget {
            entity_id: "chn_main".into(),
            parameter_id: "level".into(),
            scope: None,
        },
        source: AutomationSourceSpec::Curve {
            interpolation: CurveKind::Linear,
            points: vec![
                AutomationPoint {
                    beat: beat(0, 1),
                    value: 0.1,
                    curve: None,
                },
                AutomationPoint {
                    beat: beat(8, 1),
                    value: 0.95,
                    curve: None,
                },
            ],
        },
        priority: None,
        combine: None,
        playback: Some(AutomationPlayback::Playlist),
        loop_spec: None,
        last_beat: None,
    });
    unsplit.automation_clips = Some(vec![AutomationClipSpec {
        id: "acl_0001".into(),
        lane_id: "auto_level".into(),
        track_id: "trk_main".into(),
        start_beat: beat(0, 1),
        duration_beats: Some(beat(8, 1)),
        source_offset_beats: None,
        enabled: None,
    }]);

    let mut split = unsplit.clone();
    split.automation_clips = Some(vec![
        AutomationClipSpec {
            id: "acl_0001".into(),
            lane_id: "auto_level".into(),
            track_id: "trk_main".into(),
            start_beat: beat(0, 1),
            duration_beats: Some(beat(4, 1)),
            source_offset_beats: None,
            enabled: None,
        },
        AutomationClipSpec {
            id: "acl_0002".into(),
            lane_id: "auto_level".into(),
            track_id: "trk_main".into(),
            start_beat: beat(4, 1),
            duration_beats: Some(beat(4, 1)),
            source_offset_beats: Some(beat(4, 1)),
            enabled: None,
        },
    ]);

    let (l1, r1, _) = render_frames(&unsplit, 8 * BEAT);
    let (l2, r2, _) = render_frames(&split, 8 * BEAT);
    assert_eq!(
        l1, l2,
        "automation clip split must match bit-identically (L)"
    );
    assert_eq!(
        r1, r2,
        "automation clip split must match bit-identically (R)"
    );
}

#[test]
fn sample_clip_split_preserves_phase_across_off_repitch_and_stretch() {
    for mode in [TempoSync::Off, TempoSync::Repitch, TempoSync::Stretch] {
        let dir = out_dir(&format!("split-sample-{mode:?}"));
        let content: Vec<f32> = (0..(8 * BEAT))
            .map(|i| (2.0 * std::f32::consts::PI * 220.0 * (i as f32) / (SR as f32)).sin() * 0.5)
            .collect();
        let sample = sample_asset(&dir, "smp_tone", &content, (8, 1));

        let mut unsplit = base_snapshot();
        unsplit.samples.push(sample);
        unsplit
            .tracks
            .push(track("trk_audio", &["chn_audio"], &[], &["scl_0001"]));
        unsplit.channels.push(channel(
            "chn_audio",
            "mix_audio",
            wavetable_ref(&[]),
            vec![],
        ));
        unsplit
            .mixer_channels
            .push(mixer_channel("mix_audio", vec![], vec![]));
        let mut clip = sample_clip("scl_0001", "smp_tone", "trk_audio", Some((8, 1)));
        clip.tempo_sync = Some(mode);
        clip.loop_spec = None;
        unsplit.sample_clips.push(clip);

        let mut split = unsplit.clone();
        split.tracks[0].sample_clip_ids = vec!["scl_0001".into(), "scl_0002".into()];
        split.sample_clips[0].duration_beats = Some(beat(3, 1));
        split.sample_clips[0].source_offset_beats = Some(beat(0, 1));
        let mut right = sample_clip("scl_0002", "smp_tone", "trk_audio", Some((5, 1)));
        right.start_beat = beat(3, 1);
        right.source_offset_beats = Some(beat(3, 1));
        right.tempo_sync = Some(mode);
        right.loop_spec = None;
        split.sample_clips.push(right);

        let (l1, _, lat1) = render_frames(&unsplit, 8 * BEAT);
        let (l2, _, lat2) = render_frames(&split, 8 * BEAT);
        assert_eq!(lat1, lat2);
        assert_eq!(l1.len(), l2.len());
        let split_frame = 3 * BEAT + lat1 as usize;
        let pre_guard = if mode == TempoSync::Off {
            80 + lat1 as usize
        } else {
            0
        };
        let pre_diff = l1[..split_frame - pre_guard]
            .iter()
            .zip(l2[..split_frame - pre_guard].iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        let post_guard = if mode == TempoSync::Off { 2048 } else { 0 };
        let post_diff = l1[split_frame + post_guard..]
            .iter()
            .zip(l2[split_frame + post_guard..].iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            pre_diff <= 1e-6 && post_diff <= 1e-6,
            "{mode:?}: expected exact split continuity (pre={pre_diff}, post={post_diff})"
        );
    }
}
