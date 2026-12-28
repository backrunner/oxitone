//! Verify PCM delivery after the monitor rebuilds the output.
use super::*;

struct ManualSink(StreamInfo);

impl RunningSink for ManualSink {
    fn info(&self) -> &StreamInfo {
        &self.0
    }
}

#[test]
fn paused_format_change_rebuilds_the_channel_layout() {
    let (session, monitor) = setup(LatencyMode::Direct, DeviceChangePolicy::Pause);
    wait_until(|| session.cursor() >= 256);
    let (prepared, mut pull) = monitor
        .rebuild(DeviceEvent::OutputFormatChanged, |target| {
            assert_eq!(target, OutputTarget::Current(0));
            Ok(Prepared::Simulated(SimulatedSinkConfig {
                channels: 4,
                ..sink(48_000., 128)
            }))
        })
        .unwrap()
        .unwrap();
    *session.shared.sink.lock().unwrap() = Some(Box::new(ManualSink(prepared.info())));
    let mut pcm = [1.0f32; 512];
    pull(&mut pcm);
    assert_eq!(session.transport_state(), TransportState::Paused);
    assert_eq!(pcm, [0.; 512]);
    session
        .transport(TransportCmd::Play {
            from: Some(0),
            loop_region: None,
        })
        .unwrap();
    let mut audible = false;
    for _ in 0..12 {
        pcm.fill(1.);
        pull(&mut pcm);
        for &[l, r, a, b] in pcm.as_chunks::<4>().0 {
            assert_eq!([a, b], [0., 0.]);
            audible |= l.abs() > 0.01 && r.abs() > 0.01;
        }
    }
    assert!(audible);
    assert_eq!(session.cursor(), 12 * 128);
}

#[test]
fn resumed_device_pcm_matches_offline_after_changing_clocks() {
    // Exercise the real output chain. Only the driver clock is manual.
    let (session, monitor) = setup(LatencyMode::Direct, DeviceChangePolicy::Pause);
    wait_until(|| session.cursor() >= 256);
    let generation = session.active_graph_generation();
    let (prepared, mut pull) = monitor
        .rebuild(DeviceEvent::NominalRateChanged, |target| {
            assert_eq!(target, OutputTarget::Current(0));
            Ok(Prepared::Simulated(sink(44_100., 128)))
        })
        .unwrap()
        .unwrap();
    *session.shared.sink.lock().unwrap() = Some(Box::new(ManualSink(prepared.info())));
    // Five paused project blocks fill a four-block device ring. The next
    // block needs 118 frames + 8 of slack, leaving a minimum of 347 ready.
    let produced = |frames: usize| frames.saturating_sub(140).saturating_mul(147).div_ceil(160);
    let lead = 5 * 128;
    let occupancy = &session.shared.counters.ring_occupancy_frames;
    wait_until(|| occupancy.load(Ordering::Relaxed) == produced(lead));
    assert_eq!(session.transport_state(), TransportState::Paused);
    assert_eq!(session.active_graph_generation(), generation);
    session
        .transport(TransportCmd::Play {
            from: Some(0),
            loop_region: None,
        })
        .unwrap();
    wait_until(|| session.cursor() == 0 && session.transport_state() == TransportState::Playing);
    let mut pcm = vec![0.; 147 * 128 * 2];
    for (i, block) in pcm.as_chunks_mut::<256>().0.iter_mut().enumerate() {
        wait_until(|| produced(lead + session.cursor() as usize) >= i * 128 + 347);
        pull(block);
    }
    let diagnostics = session.snapshot_diagnostics();
    assert_eq!(diagnostics.xruns, 0);
    assert_eq!(diagnostics.nan_blocks, 0);
    assert!(pcm.iter().any(|x| x.abs() > 0.01));
    let mut graph = compile_graph();
    graph.seek(0);
    let mut left = vec![0.; lead + 162 * 128];
    let mut right = left.clone();
    for (l, r) in left[lead..]
        .chunks_mut(128)
        .zip(right[lead..].chunks_mut(128))
    {
        graph.process_block(l, r);
    }
    for (ch, input) in [left, right].iter().enumerate() {
        let expected = oxitone_samples::resample::resample_channel(input, 48_000, 44_100);
        for (i, frame) in pcm.as_chunks::<2>().0.iter().enumerate() {
            assert_eq!(frame[ch], expected[i], "frame {i}, channel {ch}");
        }
    }
}

#[test]
fn latency_reports_the_longest_active_slice_in_project_frames() {
    let (session, _) = setup(LatencyMode::Buffered, DeviceChangePolicy::Pause);
    let info = StreamInfo {
        max_frames_per_slice: 129,
        ..sink(48_000., 128).info()
    };
    *session.shared.sink.lock().unwrap() = Some(Box::new(ManualSink(info)));
    let latency = session.output_latency().unwrap();
    assert_eq!(latency.device_buffer, 129);
    assert_eq!(latency.frames, 512 + 129 + 24 + 10);
    assert_eq!(latency.seconds, 675. / 48_000.);
}
