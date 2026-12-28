//! Keep the callback's frame counts and graph identity through delayed polling.
use super::*;
use crate::realtime::tests::{compile_graph, fresh_queues, playable_snapshot};
use crate::{builtin_registry, RenderGraphOptions, SampleStore};

#[test]
fn partial_reads_keep_the_prefix_and_report_device_frames_at_the_observed_cursor() {
    let (_, _, events, counters, mirror) = fresh_queues();
    let ring = Arc::new(SpscRing::new(8, 2));
    assert_eq!(ring.write_frames(&[0.75, -0.75, 0.5, -0.5]), 2);
    mirror.store_generation(9);
    mirror.store(TransportState::Playing, 2345);
    mirror.store_busiest(Some(1));
    let mut pull = make_buffered_pull(ring, counters.clone(), events.clone(), mirror.clone(), None);
    let mut pcm = [f32::NAN; 6];
    pull(&mut pcm);
    assert_eq!(pcm, [0.75, -0.75, 0.5, -0.5, 0., 0.]);
    mirror.store(TransportState::Playing, 2473);
    mirror.store_busiest(Some(0));
    pull(&mut pcm);
    assert_eq!(pcm, [0.; 6]);
    mirror.store_generation(10);
    assert_eq!(mirror.busiest(), (10, None));
    assert_eq!(counters.xruns.load(Ordering::Relaxed), 2);
    let ids = ["left".to_string(), "right".to_string()];
    let first = events.pop().unwrap();
    assert_eq!((first.frame, first.missing, first.requested), (2345, 1, 3));
    let event = first.diagnostic(9, &ids);
    assert_eq!(event.code, event_codes::UNDERRUN);
    assert!(event.message().contains("zero-filled 1 of 3 device frames"));
    assert!(event.message().contains("busiest channel right"));
    let next = events.pop().unwrap();
    assert_eq!((next.frame, next.missing, next.requested), (2473, 3, 3));
    assert!(next
        .diagnostic(9, &ids)
        .message()
        .contains("busiest channel left"));
    assert!(events.pop().is_none());
}

#[test]
fn a_full_event_queue_does_not_hide_xruns_or_interrupt_zero_filling() {
    let (_, _, _, counters, mirror) = fresh_queues();
    let events = Arc::new(SpscQueue::new(2));
    let mut pull = make_buffered_pull(
        Arc::new(SpscRing::new(8, 6)),
        counters.clone(),
        events.clone(),
        mirror,
        None,
    );
    for _ in 0..3 {
        let mut pcm = [1.; 24];
        pull(&mut pcm);
        assert_eq!(pcm, [0.; 24]);
    }
    assert_eq!(counters.xruns.load(Ordering::Relaxed), 3);
    assert_eq!(counters.queue_drops.load(Ordering::Relaxed), 1);
    for _ in 0..2 {
        let event = events.pop().unwrap();
        assert_eq!((event.missing, event.requested), (4, 4));
        assert!(event.channel.is_none());
    }
}

#[test]
fn a_delayed_diagnostic_never_resolves_an_index_against_another_graph() {
    let initial = compile_graph();
    let old = initial.generation();
    assert_eq!(initial.busiest_channel(), None);
    // Use a simulated direct sink so only the explicit test observations
    // below can enter the buffered callback's event queue.
    let session = RealtimeSession::start_simulated(
        initial,
        RealtimeConfig {
            latency_mode: LatencyMode::Direct,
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
    let report = |generation| {
        session
            .shared
            .callback_events
            .push(Underrun {
                frame: 12,
                requested: 128,
                missing: 4,
                generation,
                channel: Some(0),
            })
            .unwrap()
    };
    report(old);
    let before = session.snapshot_diagnostics();
    assert!(before
        .events
        .iter()
        .any(|e| e.message().contains("busiest channel chn_a")));
    report(old);
    let mut snapshot = playable_snapshot();
    snapshot.channels[0].id = "chn_new".into();
    snapshot.tracks[0].channel_ids[0] = "chn_new".into();
    let next = Box::new(
        RenderGraph::compile(
            &snapshot,
            &builtin_registry().unwrap(),
            &SampleStore::new(None),
            &RenderGraphOptions::default(),
        )
        .unwrap(),
    );
    let newest = next.generation();
    assert_ne!(old, newest);
    session.replace_graph(next).unwrap();
    report(newest);
    let after = session.snapshot_diagnostics();
    let mut underruns = after
        .events
        .iter()
        .filter(|e| e.code == event_codes::UNDERRUN);
    assert!(underruns
        .next()
        .unwrap()
        .message()
        .contains("busiest channel unknown"));
    assert!(underruns
        .next()
        .unwrap()
        .message()
        .contains("busiest channel chn_new"));
    assert!(underruns.next().is_none());
}
