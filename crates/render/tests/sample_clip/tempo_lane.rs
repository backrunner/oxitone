//! Clip windows and native-rate loops while a tempo automation lane moves the project clock.
use super::*;
use oxitone_core::wire::{
    AutomationLaneSpec, AutomationPoint, AutomationSourceSpec, AutomationTarget, Curve, CurveKind,
    ProjectSnapshot,
};
use oxitone_render::{RenderGraph, RenderGraphOptions};

fn automate_tempo(snapshot: &mut ProjectSnapshot, points: &[(i64, f64, Curve)]) {
    let source = AutomationSourceSpec::Curve {
        interpolation: CurveKind::Linear,
        points: points
            .iter()
            .map(|(at, bpm, curve)| AutomationPoint {
                beat: beat(*at, 1),
                value: oxitone_transport::bpm_to_normalized(*bpm),
                curve: Some(*curve),
            })
            .collect(),
    };
    snapshot.automation = vec![AutomationLaneSpec {
        priority: None,
        playback: None,
        id: "auto_tempo".into(),
        target: AutomationTarget {
            scope: None,
            entity_id: snapshot.id.clone(),
            parameter_id: "tempo".into(),
        },
        source,
        combine: None,
        loop_spec: None,
        last_beat: None,
    }];
}

fn plan(snapshot: &ProjectSnapshot) -> oxitone_graph::RenderPlan {
    let registry = builtin_registry().unwrap();
    oxitone_graph::compile_plan(
        snapshot,
        &registry,
        &SampleStore::new(None),
        &Default::default(),
    )
    .unwrap()
}

/// Content beats 4..8 placed at project beat 0, with the tempo doubling at project beat 2.
fn trimmed_to_project_start(name: &str, mode: TempoSync) -> ProjectSnapshot {
    let mut snapshot = clip_snapshot(&out_dir(name), mode);
    automate_tempo(
        &mut snapshot,
        &[(0, 120.0, Curve::Step {}), (2, 240.0, Curve::Step {})],
    );
    snapshot.sample_clips[0].source_offset_beats = Some(beat(4, 1));
    snapshot.sample_clips[0].duration_beats = Some(beat(4, 1));
    snapshot
}

#[test]
fn synced_clips_trimmed_past_the_project_start_follow_the_tempo_under_them() {
    for (mode, tolerance) in [(TempoSync::Repitch, 64), (TempoSync::Stretch, 320)] {
        let snapshot = trimmed_to_project_start(&format!("trim-lane-{mode:?}"), mode);
        let (left, _, latency) = render_frames(&snapshot, 3 * BEAT + 128);
        let expected: Vec<usize> = [0, BEAT, 2 * BEAT, 2 * BEAT + BEAT / 2]
            .map(|frame| frame + latency as usize)
            .to_vec();
        assert_onsets_match_threshold(&left, &expected, tolerance, 0.05, &format!("{mode:?}"));
    }
}

#[test]
fn seeking_into_a_trimmed_synced_clip_lands_on_the_same_content() {
    for (mode, tolerance) in [(TempoSync::Repitch, 64), (TempoSync::Stretch, 320)] {
        let snapshot = trimmed_to_project_start(&format!("trim-seek-{mode:?}"), mode);
        let registry = builtin_registry().unwrap();
        let mut graph = RenderGraph::compile(
            &snapshot,
            &registry,
            &SampleStore::new(None),
            &RenderGraphOptions::default(),
        )
        .unwrap();
        let from = BEAT + BEAT / 2;
        graph.seek(from as u64);
        graph.transport_mut().begin_render(from as u64);
        let latency = graph.graph_latency_frames() as usize;
        let (mut left, mut block_l, mut block_r) = (Vec::new(), [0.0; 128], [0.0; 128]);
        while left.len() < BEAT + BEAT / 2 {
            graph.process_block(&mut block_l, &mut block_r);
            left.extend_from_slice(&block_l);
        }
        let expected = [BEAT / 2 + latency, BEAT + latency];
        assert_onsets_match_threshold(&left, &expected, tolerance, 0.05, &format!("{mode:?}"));
    }
}

/// Four clicks in two seconds, looped twice without a declared musical length.
fn native_loop(name: &str) -> ProjectSnapshot {
    let dir = out_dir(name);
    let mut snapshot = clip_snapshot(&dir, TempoSync::Off);
    let content = click_train(4 * BEAT, BEAT);
    let mut sample = sample_asset(&dir, "smp_clicks", &content, (4, 1));
    sample.musical_length_beats = None;
    snapshot.samples = vec![sample];
    snapshot.sample_clips[0].duration_beats = None;
    snapshot.sample_clips[0].loop_spec = Some(LoopSpec {
        start_beat: None,
        length_beats: beat(4, 1),
        count: Some(2),
        last_beat: None,
    });
    snapshot
}

#[test]
fn native_loops_keep_every_repeat_when_the_tempo_rises() {
    let mut snapshot = native_loop("native-loop-lane");
    automate_tempo(
        &mut snapshot,
        &[(0, 120.0, Curve::Step {}), (4, 240.0, Curve::Step {})],
    );
    let compiled = plan(&snapshot);
    let clip = &compiled.sample_clips[0];
    let region = clip.loop_region.unwrap();
    // Two passes of two seconds: four beats at 120 BPM, then eight at 240 BPM.
    assert_eq!((region.start_frame, region.end_frame), (0, 4 * BEAT as u64));
    assert!(
        clip.end_frame.abs_diff(8 * BEAT as u64) <= 2,
        "{}",
        clip.end_frame
    );
    assert!(region.until_frame.abs_diff(8 * BEAT as u64) <= 2);
    assert!((compiled.content_end_beat.to_f64() - 12.0).abs() < 1e-3);

    let (left, _, latency) = render_frames(&snapshot, 9 * BEAT);
    let expected: Vec<usize> = (0..8).map(|k| k * BEAT + latency as usize).collect();
    // The loop crossfade softens the click that sits on the seam.
    assert_onsets_match(&left, &expected, 64, "native loop");
}

#[test]
fn native_loop_regions_cover_the_beats_they_span_under_a_ramp() {
    let mut snapshot = native_loop("native-region-lane");
    automate_tempo(
        &mut snapshot,
        &[(0, 120.0, Curve::Step {}), (1, 240.0, Curve::Step {})],
    );
    snapshot.sample_clips[0].loop_spec = Some(LoopSpec {
        start_beat: Some(beat(1, 1)),
        length_beats: beat(2, 1),
        count: None,
        last_beat: Some(beat(9, 1)),
    });
    let compiled = plan(&snapshot);
    let clip = &compiled.sample_clips[0];
    let region = clip.loop_region.unwrap();
    // Beat 1 is 0.5 s in; the next two beats last 0.25 s each.
    assert!(region.start_frame.abs_diff(BEAT as u64) <= 1);
    assert!(region.end_frame.abs_diff(2 * BEAT as u64) <= 1);
    // Looping stops at beat 9, then the remaining second of content plays out.
    let until = compiled.tempo.beat_to_frame(beat(9, 1));
    assert_eq!(region.until_frame, until);
    assert!(clip.end_frame.abs_diff(until + 2 * BEAT as u64) <= 2);
}
