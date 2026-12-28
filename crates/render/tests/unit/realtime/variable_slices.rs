//! A HAL device can alternate between nominal and slightly larger pulls.
//! Use the real worker and pull closure with deterministic producer timing.
use super::{
    conversion::{build_chain, direct_compatible, valid_stream},
    layout::DeviceLayout,
    ring::{SpscQueue, WorkerWake},
    tests::{compile_graph, fresh_queues},
    worker::{make_buffered_pull, PullWake, WorkerCore},
    RealtimeConfig, SimulatedSinkConfig,
};
use oxitone_io_macos::StreamInfo;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

fn device(rate: u32, minimum: u32, maximum: u32) -> StreamInfo {
    StreamInfo {
        max_frames_per_slice: maximum,
        ..SimulatedSinkConfig {
            sample_rate: rate.into(),
            frames_per_slice: minimum,
            channels: 2,
            latency_frames: 0,
            safety_offset_frames: 0,
        }
        .info()
    }
}

#[test]
fn direct_requires_a_fixed_slice_even_if_the_minimum_matches() {
    assert!(direct_compatible(&device(48_000, 128, 128), 48_000., 128));
    for info in [
        device(48_000, 128, 129),
        device(48_000, 127, 128),
        device(48_000, 256, 256),
        device(44_100, 128, 128),
    ] {
        assert!(valid_stream(&info));
        assert!(!direct_compatible(&info, 48_000., 128));
    }
    assert!(!valid_stream(&device(48_000, 128, 127)));
}

#[test]
fn a_shorter_pull_cannot_strand_the_next_maximum_slice() {
    let cfg = RealtimeConfig {
        render_ahead_blocks: 2,
        ..Default::default()
    };
    let (ring, _, block) = build_chain(&device(48_000, 255, 256), &cfg, 48_000., 128);
    assert_eq!(ring.capacity_frames(), 256 + block - 1);
    assert_eq!(ring.write_frames(&[0.; 512]), 256);
    assert_eq!(ring.read_frames(&mut [0.; 510]), 255);
    assert_eq!(ring.write_frames(&[0.; 256]), 128);
    assert_eq!(ring.write_frames(&[0.; 256]), 128);
    assert_eq!(ring.read_frames(&mut [0.; 512]), 256);
}

#[test]
fn alternating_slices_preserve_every_frame_at_native_and_converted_rates() {
    for rate in [44_100, 48_000, 96_000, 176_400, 192_000] {
        for minimum in [128, 255, 512] {
            compare(rate, minimum);
        }
    }
}

fn compare(rate: u32, minimum: u32) {
    let info = device(rate, minimum, minimum + 1);
    let cfg = RealtimeConfig {
        render_ahead_blocks: 2,
        ..Default::default()
    };
    let (ring, src, bound) = build_chain(&info, &cfg, 48_000., 128);
    let (commands, events, callback_events, counters, mirror) = fresh_queues();
    let token = Arc::new(WorkerWake::new());
    let wake = PullWake::new(&token, bound, src.as_deref());
    let mut worker = WorkerCore::new(
        compile_graph(),
        ring.clone(),
        src,
        commands,
        Arc::new(SpscQueue::new(16)),
        Arc::new(AtomicBool::new(false)),
        events,
        counters.clone(),
        mirror.clone(),
        Arc::new(Mutex::new(None)),
        DeviceLayout::from(&info),
        bound,
    );
    let mut pull = make_buffered_pull(ring, counters.clone(), callback_events, mirror, Some(wake));
    let mut actual = Vec::new();
    for n in 0..256 {
        let mut attempts = 0;
        while worker.has_render_capacity() {
            worker.render_block();
            attempts += 1;
            assert!(attempts <= 8, "worker failed to refill the ring");
        }
        let first = actual.len();
        let frames = minimum as usize + (n % 2);
        actual.resize(first + 2 * frames, f32::NAN);
        // No worker runs concurrently. A notification must correspond exactly
        // to a full write becoming possible, including after several pulls.
        token.mark_parked();
        pull(&mut actual[first..]);
        assert_eq!(
            !token.is_parked(),
            worker.has_render_capacity(),
            "rate {rate}, minimum {minimum}, pull {n}"
        );
    }
    assert_eq!(counters.xruns.load(Ordering::Relaxed), 0);
    assert!(actual.iter().any(|x| x.abs() > 0.01));
    let mut graph = compile_graph();
    let blocks = counters.blocks.load(Ordering::Relaxed) as usize + 4;
    let mut left = vec![0.; blocks * 128];
    let mut right = left.clone();
    for (l, r) in left.chunks_mut(128).zip(right.chunks_mut(128)) {
        graph.process_block(l, r);
    }
    for (ch, input) in [left, right].iter().enumerate() {
        let reference = oxitone_samples::resample::resample_channel(input, 48_000, rate);
        for (frame, pair) in actual.as_chunks::<2>().0.iter().enumerate() {
            assert_eq!(
                pair[ch].to_bits(),
                reference[frame].to_bits(),
                "rate {rate}, minimum {minimum}, frame {frame}, channel {ch}"
            );
        }
    }
}
