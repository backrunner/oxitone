//! Simulated-sink realtime stress test: rapid graph hot-swaps, generation-tagged
//! live parameter preview floods (including stale-generation drops), and rapid
//! transport play/pause/seek/loop transitions. Never opens any system audio device.

mod common;

use std::time::{Duration, Instant};

use common::{base_snapshot, channel, note, pattern, pattern_clip, track};
use oxitone_render::params::{resolve_parameter_event, ParamTargetIndex, ParameterEventInput};
use oxitone_render::realtime::{
    RealtimeConfig, RealtimeSession, SimulatedSinkConfig, TransportCmd,
};
use oxitone_render::{builtin_registry, RenderGraph, RenderGraphOptions, SampleStore};

fn build_graph(level: f64) -> (Box<RenderGraph>, ParamTargetIndex) {
    let mut snapshot = base_snapshot();
    snapshot
        .tracks
        .push(track("trk_a", &["chn_a"], &["pcl_a"], &[]));
    snapshot.patterns.push(pattern(
        "pat_a",
        (4, 1),
        vec![
            note(60, (0, 1), (1, 1), 0.7),
            note(64, (1, 1), (1, 1), 0.7),
            note(67, (2, 1), (1, 1), 0.7),
            note(72, (3, 1), (1, 1), 0.7),
        ],
    ));
    snapshot
        .pattern_clips
        .push(pattern_clip("pcl_a", "pat_a", "trk_a", (0, 1), (32, 1)));
    let mut ch = channel("chn_a", "mix_master", common::wavetable_ref(&[]), vec![]);
    ch.level = level;
    snapshot.channels.push(ch);
    let graph = RenderGraph::compile(
        &snapshot,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &RenderGraphOptions::default(),
    )
    .unwrap();
    let index = ParamTargetIndex::from_graph(&graph);
    (Box::new(graph), index)
}

#[test]
fn rapid_hot_swaps_generation_tagged_previews_and_transport_stress_on_simulated_sink() {
    let (initial, mut index) = build_graph(0.5);
    let mut current_gen = initial.generation();
    let session = RealtimeSession::start_simulated(
        initial,
        RealtimeConfig {
            render_ahead_blocks: 16,
            ..RealtimeConfig::default()
        },
        SimulatedSinkConfig {
            sample_rate: 48_000.0,
            frames_per_slice: 128,
            channels: 2,
            latency_frames: 24,
            safety_offset_frames: 10,
        },
        None,
    )
    .map_err(|e| e.error)
    .unwrap();

    session
        .transport(TransportCmd::Play {
            from: Some(0),
            loop_region: Some((0, 96_000)),
        })
        .unwrap();

    let mut last_observed_gen = session.active_graph_generation();
    assert_eq!(last_observed_gen, current_gen);

    for step in 1..=32u32 {
        let level = 0.25 + (f64::from(step % 8) * 0.08);
        let (next, next_index) = build_graph(level);
        let next_gen = next.generation();
        assert!(next_gen > current_gen);
        session.replace_graph(next).unwrap();

        // Flood both stale-generation (must be dropped) and current-generation live previews.
        for j in 0..8u32 {
            let stale_val = 0.1 + f64::from(j) * 0.05;
            if let Ok(mut ev) = resolve_parameter_event(
                &index,
                &ParameterEventInput {
                    entity_id: "chn_a".into(),
                    parameter_id: "level".into(),
                    value: stale_val,
                    at_frame: None,
                },
                0,
            ) {
                ev.generation = Some(current_gen);
                let _ = session.enqueue_parameter(ev);
            }
            if let Ok(mut ev) = resolve_parameter_event(
                &next_index,
                &ParameterEventInput {
                    entity_id: "chn_a".into(),
                    parameter_id: "level".into(),
                    value: level,
                    at_frame: None,
                },
                0,
            ) {
                ev.generation = Some(next_gen);
                let _ = session.enqueue_parameter(ev);
            }
        }

        // Interleave rapid transport commands (seek / pause / resume with loop).
        match step % 4 {
            0 => {
                let _ = session.transport(TransportCmd::Seek {
                    frame: u64::from(step) * 512,
                });
            }
            1 => {
                let _ = session.transport(TransportCmd::Pause);
            }
            2 => {
                let _ = session.transport(TransportCmd::Play {
                    from: None,
                    loop_region: Some((0, 96_000)),
                });
            }
            _ => {}
        }

        current_gen = next_gen;
        index = next_index;

        let observed = session.active_graph_generation();
        assert!(
            observed >= last_observed_gen,
            "active_graph_generation regressed from {last_observed_gen} to {observed}"
        );
        last_observed_gen = observed;
        std::thread::sleep(Duration::from_millis(2));
    }

    // Wait for the render thread to acknowledge the final graph generation cleanly.
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && session.active_graph_generation() < current_gen {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        session.active_graph_generation(),
        current_gen,
        "render thread must acknowledge the final graph generation"
    );

    let diag = session.snapshot_diagnostics();
    assert!(
        !diag.events.iter().any(|e| e.code == "RealtimeFault"),
        "stress run must produce zero RealtimeFault diagnostics: {:?}",
        diag.events
    );
    drop(session);
}

#[test]
fn a_full_schedule_rejects_before_the_audio_thread_and_recovers_on_swap() {
    for mode in [
        oxitone_core::wire::LatencyMode::Buffered,
        oxitone_core::wire::LatencyMode::Direct,
    ] {
        let (mut graph, index) = build_graph(0.5);
        let event = ParameterEventInput {
            entity_id: "chn_a".into(),
            parameter_id: "level".into(),
            value: 0.25,
            at_frame: Some(48_000),
        };
        // Keep one slot free. Neither the first command still in flight nor
        // the entries compiled before session startup may be counted twice.
        for _ in 0..4095 {
            graph.enqueue_parameter(&event).unwrap();
        }
        let session = RealtimeSession::start_simulated(
            graph,
            RealtimeConfig {
                latency_mode: mode,
                ..Default::default()
            },
            SimulatedSinkConfig {
                sample_rate: 48_000.,
                frames_per_slice: 128,
                channels: 2,
                latency_frames: 0,
                safety_offset_frames: 0,
            },
            None,
        )
        .map_err(|e| e.error)
        .unwrap();
        let send =
            || session.enqueue_parameter(resolve_parameter_event(&index, &event, 0).unwrap());
        send().unwrap();
        assert_eq!(
            send().unwrap_err().code,
            oxitone_core::codes::REALTIME_FAULT
        );
        session
            .transport(TransportCmd::Play {
                from: Some(48_000),
                loop_region: None,
            })
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while session.cursor() <= 48_000 {
            assert!(Instant::now() < deadline, "simulated playback stalled");
            std::thread::sleep(Duration::from_millis(2));
        }
        send().unwrap();
        session.replace_graph(build_graph(0.5).0).unwrap();
        send().unwrap();
    }
}
