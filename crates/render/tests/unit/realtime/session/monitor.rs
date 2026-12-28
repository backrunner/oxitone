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
            assert_eq!(latency.project_sample_rate, 48_000.);
            assert_eq!(latency.device_sample_rate, rate);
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

#[path = "monitor/playback.rs"]
mod playback;
