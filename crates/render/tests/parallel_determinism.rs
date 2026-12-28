#[path = "common/allocations.rs"]
mod allocations;
mod common;

use common::*;
use oxitone_render::{builtin_registry, RenderGraph, SampleStore};

fn multi_track_multi_bus_snapshot() -> oxitone_core::wire::ProjectSnapshot {
    let mut s = base_snapshot();
    // 2 parallel leaf buses -> 1 FX return bus -> master (2 parallel DAG levels).
    s.mixer_channels.push(mixer_channel(
        "mix_bus_a",
        vec![effect_ref("oxitone.eq", &[("band2.gainDb", 2.5)])],
        vec![send("mix_fx", 0.25, false)],
    ));
    s.mixer_channels.push(mixer_channel(
        "mix_bus_b",
        vec![effect_ref("oxitone.compressor", &[("thresholdDb", -18.0)])],
        vec![send("mix_fx", 0.2, false)],
    ));
    s.mixer_channels.push(mixer_channel(
        "mix_fx",
        vec![effect_ref("oxitone.reverb", &[])],
        vec![],
    ));

    for idx in 0..8usize {
        let ch_id = format!("chn_{idx}");
        let trk_id = format!("trk_{idx}");
        let pat_id = format!("pat_{idx}");
        let pcl_id = format!("pcl_{idx}");
        let bus = if idx % 2 == 0 {
            "mix_bus_a"
        } else {
            "mix_bus_b"
        };
        let inst = wavetable_ref(&[("filter.cutoff", 1800.0 + idx as f64 * 250.0)]);
        let fx = if idx % 3 == 0 {
            vec![effect_ref("oxitone.saturator", &[("driveDb", 6.0)])]
        } else {
            vec![]
        };
        s.channels.push(channel(&ch_id, bus, inst, fx));
        s.tracks.push(track(&trk_id, &[&ch_id], &[&pcl_id], &[]));
        s.patterns.push(pattern(
            &pat_id,
            (2, 1),
            vec![
                note((48 + idx as u8 * 3) % 84, (0, 1), (1, 4), 0.8),
                note((55 + idx as u8 * 2) % 84, (1, 2), (1, 4), 0.75),
            ],
        ));
        s.pattern_clips
            .push(pattern_clip(&pcl_id, &pat_id, &trk_id, (0, 1), (2, 1)));
    }
    s
}

#[test]
fn parallel_graph_is_bitwise_deterministic_and_allocation_free() {
    let snapshot = multi_track_multi_bus_snapshot();
    let registry = builtin_registry().unwrap();
    let store = SampleStore::new(None);
    let mut graph_a =
        RenderGraph::compile(&snapshot, &registry, &store, &Default::default()).unwrap();
    let mut graph_b =
        RenderGraph::compile(&snapshot, &registry, &store, &Default::default()).unwrap();
    graph_a.transport_mut().begin_render(0);
    graph_b.transport_mut().begin_render(0);

    let (mut la, mut ra) = ([0.0f32; 128], [0.0f32; 128]);
    let (mut lb, mut rb) = ([0.0f32; 128], [0.0f32; 128]);
    let mut peak = 0.0f32;

    let (allocs, frees) = allocations::count(|| {
        for block in 0..80 {
            graph_a.process_block(&mut la, &mut ra);
            graph_b.process_block(&mut lb, &mut rb);
            assert_eq!(la, lb, "left channel mismatch at block {block}");
            assert_eq!(ra, rb, "right channel mismatch at block {block}");
            for &v in la.iter().chain(ra.iter()) {
                assert!(v.is_finite());
                peak = peak.max(v.abs());
            }
        }
    });
    assert_eq!(
        (allocs, frees),
        (0, 0),
        "parallel graph allocated on RT path"
    );
    assert!(peak > 0.05, "expected audible output, got peak {peak}");
}

#[test]
fn loop_wrap_restores_fresh_audio_without_allocating_or_carrying_feedback() {
    let mut s = multi_track_multi_bus_snapshot();
    s.mixer_channels[2].inserts.push(effect_ref(
        "oxitone.delay",
        &[
            ("timeSeconds", 0.00251),
            ("feedback", 0.75),
            ("pingPong", 1.),
            ("modDepth", 0.15),
        ],
    ));
    let mut graph = RenderGraph::compile(
        &s,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &Default::default(),
    )
    .unwrap();
    // The end of the loop lands inside the last block. Every sample of
    // the wrapped section, including the first partial block, must repeat.
    const PERIOD: usize = 4093;
    graph.transport_mut().play_from(0, Some((0, PERIOD as u64)));
    let (mut left, mut right) = ([0.; 128], [0.; 128]);
    let mut first = vec![[0.; 2]; PERIOD];
    let mut peak = 0f32;
    let (allocs, frees) = allocations::count(|| {
        for block in 0..160 {
            graph.process_block(&mut left, &mut right);
            for (i, (l, r)) in left.iter().zip(&right).enumerate() {
                let n = block * 128 + i;
                if n < PERIOD {
                    first[n] = [*l, *r];
                    peak = peak.max(l.abs()).max(r.abs());
                } else {
                    assert_eq!([*l, *r], first[n % PERIOD], "frame {n}");
                }
            }
        }
    });
    assert_eq!((allocs, frees), (0, 0));
    assert!(!graph.faulted());
    assert!(peak > 0.001);
}
