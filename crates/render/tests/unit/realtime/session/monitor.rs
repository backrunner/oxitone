//! Exercise monitor decisions, transport and output through simulated sinks.
use super::*;
use crate::realtime::tests::compile_graph;

fn sink(rate: f64, frames: u32) -> SimulatedSinkConfig {
    SimulatedSinkConfig {
        sample_rate: rate,
        frames_per_slice: frames,
        channels: 2,
        latency_frames: 24,
        safety_offset_frames: 10,
    }
}

fn setup(mode: LatencyMode, policy: DeviceChangePolicy) -> (RealtimeSession, MonitorCtx) {
    let config = RealtimeConfig {
        latency_mode: mode,
        device_rate_policy: DeviceRatePolicy::Resample,
        device_change_policy: policy,
        ..Default::default()
    };
    let session =
        RealtimeSession::start_simulated(compile_graph(), config.clone(), sink(48_000., 128), None)
            .unwrap_or_else(|e| panic!("{}", e.error.message));
    let (device_tx, device_rx) = channel();
    let monitor = MonitorCtx {
        shared: session.shared.clone(),
        config,
        project_sample_rate: 48_000.,
        block_size: 128,
        device_rx,
        device_tx,
        simulated: true,
    };
    (session, monitor)
}

fn wait_until(check: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !check() {
        assert!(
            std::time::Instant::now() < deadline,
            "session did not reach expected state"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn resume(session: &RealtimeSession) {
    let cursor = session.cursor();
    session
        .transport(TransportCmd::Play {
            from: None,
            loop_region: None,
        })
        .unwrap();
    wait_until(|| session.cursor() >= cursor + 512);
    assert_eq!(session.transport_state(), TransportState::Playing);
}

fn change(monitor: &MonitorCtx, event: DeviceEvent, rate: f64, size: u32) {
    monitor.change(event, |target| {
        assert_eq!(target, OutputTarget::Current(0));
        Ok(Prepared::Simulated(sink(rate, size)))
    });
}

#[test]
fn paused_device_rate_change_requires_a_new_resampler() {
    for mode in [LatencyMode::Buffered, LatencyMode::Direct] {
        let (session, monitor) = setup(mode, DeviceChangePolicy::Pause);
        wait_until(|| session.cursor() >= 256);
        let generation = session.active_graph_generation();
        for (rate, delay, slice) in [
            (44_100., 140, 139),
            (47_999.75, 129, 128),
            (48_000., 0, 128),
        ] {
            change(&monitor, DeviceEvent::NominalRateChanged, rate, 128);
            wait_until(|| session.transport_state() == TransportState::Paused);
            let latency = session.output_latency().unwrap();
            assert_eq!((latency.resampler, latency.device_buffer), (delay, slice));
            assert!(latency.ring > 0);
            assert_eq!(generation, session.active_graph_generation());
            resume(&session);
        }
        let diagnostics = session.snapshot_diagnostics();
        assert_eq!(diagnostics.nan_blocks, 0);
        assert_eq!(diagnostics.queue_drops, 0);
    }
}

#[test]
fn paused_buffer_resize_requires_a_new_direct_output() {
    let (session, monitor) = setup(LatencyMode::Direct, DeviceChangePolicy::Pause);
    wait_until(|| session.cursor() >= 256);
    assert_eq!(session.output_latency().unwrap().ring, 0);
    change(&monitor, DeviceEvent::BufferSizeChanged, 48_000., 513);
    wait_until(|| session.transport_state() == TransportState::Paused);
    let latency = session.output_latency().unwrap();
    assert_eq!(
        (latency.resampler, latency.device_buffer, latency.ring),
        (0, 513, 640)
    );
    assert!(session
        .snapshot_diagnostics()
        .events
        .iter()
        .any(|e| e.code == event_codes::MODE_FALLBACK));
    resume(&session);
}

#[test]
fn pause_never_switches_to_a_new_default_or_removed_device() {
    let (session, monitor) = setup(LatencyMode::Direct, DeviceChangePolicy::Pause);
    wait_until(|| session.cursor() >= 256);
    monitor.change(DeviceEvent::DefaultDeviceChanged, |_| {
        panic!("unexpected reroute")
    });
    wait_until(|| session.transport_state() == TransportState::Paused);
    resume(&session);
    monitor.change(DeviceEvent::DeviceRemoved, |_| panic!("unexpected reroute"));
    assert_eq!(session.transport_state(), TransportState::Paused);
    assert!(session.output_latency().is_err());
    let play = session.transport(TransportCmd::Play {
        from: None,
        loop_region: None,
    });
    assert_eq!(play.unwrap_err().code, codes::DEVICE_UNAVAILABLE);
}

#[test]
fn compatible_refresh_keeps_direct_mode() {
    let (session, monitor) = setup(LatencyMode::Direct, DeviceChangePolicy::Pause);
    wait_until(|| session.cursor() >= 256);
    let generation = session.active_graph_generation();
    change(&monitor, DeviceEvent::BufferSizeChanged, 48_000., 128);
    wait_until(|| session.transport_state() == TransportState::Paused);
    assert_eq!(session.output_latency().unwrap().ring, 0);
    assert_eq!(generation, session.active_graph_generation());
    resume(&session);
}

#[test]
fn removal_during_a_clock_change_cannot_reopen_the_old_route() {
    let (session, monitor) = setup(LatencyMode::Buffered, DeviceChangePolicy::Pause);
    wait_until(|| session.cursor() >= 256);
    monitor.device_tx.send(DeviceEvent::DeviceRemoved).unwrap();
    monitor.change(DeviceEvent::NominalRateChanged, |_| {
        panic!("removed device")
    });
    wait_until(|| session.transport_state() == TransportState::Paused);
    assert!(session.output_latency().is_err());
    assert!(session
        .snapshot_diagnostics()
        .events
        .iter()
        .any(|e| e.code == event_codes::DEVICE_UNAVAILABLE));
}

#[test]
fn follow_default_keeps_playing_and_keeps_notifications_from_the_new_stream() {
    let (session, monitor) = setup(LatencyMode::Direct, DeviceChangePolicy::FollowDefault);
    wait_until(|| session.cursor() >= 256);
    let at = session.cursor();
    monitor.change(DeviceEvent::DefaultDeviceChanged, |target| {
        assert_eq!(target, OutputTarget::Selected);
        monitor
            .device_tx
            .send(DeviceEvent::NominalRateChanged)
            .unwrap();
        Ok(Prepared::Simulated(sink(96_000., 256)))
    });
    assert_eq!(
        monitor.device_rx.try_recv().unwrap(),
        DeviceEvent::NominalRateChanged
    );
    assert_eq!(session.output_latency().unwrap().resampler, 128);
    assert_eq!(session.transport_state(), TransportState::Playing);
    wait_until(|| session.cursor() >= at + 1024);
}

#[test]
fn failed_refresh_does_not_leave_the_old_direct_stream_running() {
    let (session, monitor) = setup(LatencyMode::Direct, DeviceChangePolicy::Pause);
    wait_until(|| session.cursor() >= 256);
    monitor.change(DeviceEvent::NominalRateChanged, |target| {
        assert_eq!(target, OutputTarget::Current(0));
        Err(device_unavailable("unsupported replacement format"))
    });
    assert_eq!(session.transport_state(), TransportState::Paused);
    assert!(session.output_latency().is_err());
    assert!(session
        .snapshot_diagnostics()
        .events
        .iter()
        .any(|e| e.code == event_codes::DEVICE_UNAVAILABLE));
}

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
