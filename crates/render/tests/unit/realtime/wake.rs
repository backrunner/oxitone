//! Exercise the real ring, write threshold and notification token in memory.
//! Leaving the token unregistered lets us observe notification decisions
//! without scheduling a thread or opening a device.
use super::*;
use crate::realtime::{
    conversion::build_chain,
    tests::fresh_queues,
    worker::{make_buffered_pull, PullWake},
    RealtimeConfig, SimulatedSinkConfig,
};
use std::sync::Arc;

fn output(rate: f64, slice: u32, token: &Arc<WorkerWake>) -> oxitone_io_macos::Pull {
    let info = SimulatedSinkConfig {
        sample_rate: rate,
        frames_per_slice: slice,
        channels: 2,
        latency_frames: 0,
        safety_offset_frames: 0,
    }
    .info();
    let (ring, src, bound) = build_chain(&info, &RealtimeConfig::default(), 48000., 128);
    let wake = PullWake::new(token, bound, src.as_deref());
    let (_, _, events, counters, mirror) = fresh_queues();
    let full = vec![0.25; 2 * ring.capacity_frames()];
    assert_eq!(ring.write_frames(&full), ring.capacity_frames());
    make_buffered_pull(ring, counters, events, mirror, Some(wake))
}

#[test]
fn small_pulls_accumulate_until_the_converter_can_write_a_block() {
    let token = Arc::new(WorkerWake::new());
    let mut pull = output(192000., 128, &token);
    token.mark_parked();
    let mut pcm = [0.; 256];
    for _ in 0..4 {
        pull(&mut pcm);
        assert!(token.is_parked());
        assert_eq!(pcm, [0.25; 256]);
    }
    // 512 free device frames still lack the converter's eight slack frames.
    pull(&mut pcm[..14]);
    assert!(token.is_parked());
    pull(&mut pcm[..2]);
    assert!(!token.is_parked());
}

#[test]
fn replacement_uses_its_own_clock_and_commands_can_wake_at_any_fill_level() {
    let token = Arc::new(WorkerWake::new());
    let mut high = output(384000., 128, &token);
    token.mark_parked();
    high(&mut [0.; 256]);
    assert!(token.is_parked());
    token.notify_force();
    assert!(!token.is_parked());
    drop(high);
    for rate in [48000., 44100.] {
        let mut pull = output(rate, 128, &token);
        token.mark_parked();
        pull(&mut [0.; 256]);
        assert!(!token.is_parked());
    }
}

#[test]
fn a_short_device_slice_can_free_the_last_required_frame() {
    let token = Arc::new(WorkerWake::new());
    let mut pull = output(48000., 64, &token);
    token.mark_parked();
    pull(&mut [0.; 128]);
    assert!(token.is_parked());
    pull(&mut [0.; 126]);
    assert!(token.is_parked());
    pull(&mut [0.; 2]);
    assert!(!token.is_parked());
}

#[test]
fn an_empty_read_still_releases_a_parked_producer() {
    let token = Arc::new(WorkerWake::new());
    let mut pull = output(48000., 128, &token);
    let mut pcm = [0.; 256];
    for _ in 0..RealtimeConfig::default().render_ahead_blocks {
        pull(&mut pcm);
        assert_eq!(pcm, [0.25; 256]);
    }
    token.mark_parked();
    pull(&mut pcm);
    assert_eq!(pcm, [0.; 256]);
    assert!(!token.is_parked());
}
