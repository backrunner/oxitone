//! Exercise the real transport window and the no-allocation graph path.
#[path = "common/allocations.rs"]
mod allocations;
mod common;

use common::*;
use oxitone_core::wire::{InstrumentRef, ProjectSnapshot, TempoSegment};
use oxitone_render::{builtin_registry, RenderGraph, RenderGraphOptions, SampleStore};

fn project(block: u32) -> ProjectSnapshot {
    let mut s = base_snapshot();
    s.block_size = block;
    let instrument = InstrumentRef {
        instance_id: None,
        plugin_id: "oxitone.noise".into(),
        plugin_version: "1.0.0".into(),
        parameters: [
            ("seed", 321.),
            ("amp.attack", 0.16),
            ("filter.type", 2.),
            ("filter.cutoff", 350.),
            ("filter.lowCutHz", 110.),
            ("filter.resonance", 0.4),
            ("filterEnv.attack", 0.04),
            ("filterEnv.amount", 6.),
            ("sweep.enabled", 1.),
            ("sweep.toHz", 12000.),
            ("sweep.beats", 1.),
            ("sweep.curve", 0.25),
            ("sweep.fade", 0.8),
            ("drift.rateHz", 3.7),
            ("drift.cutoff", 8.),
            ("drift.pan", 0.5),
            ("drift.level", 0.35),
            ("level", 0.25),
        ]
        .into_iter()
        .map(|(id, v)| (id.into(), v))
        .collect(),
        resources: None,
        state: None,
    };
    s.channels = vec![channel("chn_air", "mix_master", instrument, vec![])];
    s.tracks = vec![track("trk_air", &["chn_air"], &["pcl_air"], &[])];
    s.patterns = vec![pattern(
        "pat_air",
        (4, 1),
        vec![note(60, (17, 24000), (3, 1), 1.)],
    )];
    s.pattern_clips = vec![pattern_clip(
        "pcl_air",
        "pat_air",
        "trk_air",
        (0, 1),
        (4, 1),
    )];
    s
}

#[test]
fn seeded_motion_survives_block_splits_and_restarts_cleanly_on_seek() {
    let expected = render_frames(&project(128), 48000);
    assert!(expected.0.iter().any(|x| x.abs() > 0.01));
    for block in [64, 256] {
        let actual = render_frames(&project(block), 48000);
        for (x, y) in expected
            .0
            .iter()
            .chain(&expected.1)
            .zip(actual.0.iter().chain(&actual.1))
        {
            assert!((x - y).abs() < 1e-6, "block {block}: {x} vs {y}");
        }
    }
    let mut graph = RenderGraph::compile(
        &project(128),
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &Default::default(),
    )
    .unwrap();
    graph.transport_mut().begin_render(0);
    let mut a = [0.; 8192];
    let mut b = [0.; 8192];
    let mut right = [0.; 128];
    let counts = allocations::count(|| {
        for dst in [&mut a, &mut b] {
            graph.seek(0);
            for left in dst.chunks_mut(128) {
                graph.process_block(left, &mut right);
            }
        }
    });
    assert_eq!(counts, (0, 0));
    assert!(!graph.faulted());
    assert!(a.iter().any(|x| x.abs() > 0.001));
    assert_eq!(a, b);
}

// Compare per-sample gain before the master limiter's interpolation filters mix adjacent frames.
fn unprotected_left(snapshot: &ProjectSnapshot) -> Vec<f32> {
    let mut graph = RenderGraph::compile(
        snapshot,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &RenderGraphOptions {
            master_limiter: false,
            ..Default::default()
        },
    )
    .unwrap();
    graph.transport_mut().begin_render(0);
    let mut left = vec![0.; 128 * 320];
    for block in left.chunks_exact_mut(128) {
        graph.process_block(block, &mut [0.; 128]);
    }
    assert!(!graph.faulted());
    left
}

#[test]
fn one_beat_fade_follows_a_mid_note_tempo_change_and_holds_its_endpoint() {
    let mut s = project(128);
    s.tempo_map.push(TempoSegment {
        start_beat: beat(1, 2),
        bpm: 60.,
        curve: None,
    });
    let params = &mut s.channels[0].instrument.parameters;
    params.insert("filter.type".into(), 3.);
    params.insert("drift.level".into(), 0.);
    params.insert("drift.pan".into(), 0.);
    params.insert("sweep.curve".into(), 0.);
    params.insert("sweep.fade".into(), -1.);
    let faded = unprotected_left(&s);
    s.channels[0]
        .instrument
        .parameters
        .insert("sweep.enabled".into(), 0.);
    let dry = unprotected_left(&s);
    // Start at frame 17. Half a beat at 120 BPM, then 60 BPM.
    let mut max_error = 0.0_f32;
    for frame in 17usize..39000 {
        let beats =
            (frame.min(12000) - 17) as f64 / 24000. + frame.saturating_sub(12000) as f64 / 48000.;
        let expected = dry[frame] * (1. - beats).max(0.) as f32;
        max_error = max_error.max((expected - faded[frame]).abs());
    }
    assert!(max_error < 1e-6, "fade error {max_error}");
    assert!(faded[27000..30000].iter().any(|x| x.abs() > 0.01));
    assert!(faded[36034..].iter().all(|x| x.abs() < 1e-7));
}
