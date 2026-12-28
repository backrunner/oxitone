//! Deterministic ring-horizon checks without OS scheduling or audio devices.
use super::{
    ring::{SpscQueue, SpscRing},
    tests::{compile_graph, fresh_queues},
    worker::{ResamplerPair, WorkerCore},
};
use std::sync::{atomic::AtomicBool, Arc, Mutex};

#[test]
fn a_full_callback_always_fits_before_the_worker_runs_out_of_space() {
    for rate in [44_100.0, 48_000.0, 48_000.1, 96_000.0] {
        let info = oxitone_io_macos::StreamInfo {
            device: 0,
            sample_rate: rate,
            frames_per_slice: 513,
            max_frames_per_slice: 513,
            channels: 2,
            preferred_stereo: None,
            device_latency_frames: 0,
            safety_offset_frames: 0,
            rate_adapted: false,
            diagnostics: Vec::new(),
        };
        let (ring, src, block) =
            super::conversion::build_chain(&info, &super::RealtimeConfig::default(), 48_000.0, 128);
        assert_eq!(src.is_some(), rate != 48_000.0);
        assert_eq!(ring.write_frames(&[0.; 1024]), 512);
        let slack = if src.is_some() {
            super::conversion::SRC_SLACK
        } else {
            0
        };
        assert!(
            ring.available_to_write_frames() >= block + slack,
            "rate {rate}"
        );
    }
}

fn worker(ring: Arc<SpscRing>, resampler: Option<Box<ResamplerPair>>) -> WorkerCore {
    let (commands, events, _, counters, mirror) = fresh_queues();
    WorkerCore::new(
        compile_graph(),
        ring,
        resampler,
        commands,
        Arc::new(SpscQueue::new(16)),
        Arc::new(AtomicBool::new(false)),
        events,
        counters,
        mirror,
        Arc::new(Mutex::new(None)),
        super::layout::DeviceLayout::new(2, None),
        128,
    )
}

#[test]
fn unchanged_rate_can_fill_and_refill_the_entire_four_block_horizon() {
    let ring = Arc::new(SpscRing::new(512, 2));
    let mut core = worker(ring.clone(), None);
    for block in 0..4 {
        assert!(
            core.has_render_capacity(),
            "missing capacity for block {block}"
        );
        core.render_block();
    }
    assert!(!core.has_render_capacity());
    assert_eq!(ring.available_to_read_frames(), 512);
    assert_eq!(ring.read_frames(&mut [0.; 256]), 128);
    assert!(core.has_render_capacity());
    core.render_block();
    assert_eq!(ring.available_to_read_frames(), 512);
}

#[test]
fn resampling_still_reserves_its_extra_output_headroom() {
    let ring = Arc::new(SpscRing::new(512, 2));
    let core = worker(
        ring.clone(),
        Some(Box::new(ResamplerPair::new(48_000., 44_100., 128, 128))),
    );
    assert!(core.has_render_capacity());
    assert_eq!(ring.write_frames(&[0.; 768]), 384);
    assert!(!core.has_render_capacity()); // 128 free frames < 128 + 8.
    assert_eq!(ring.read_frames(&mut [0.; 16]), 8);
    assert!(core.has_render_capacity());
}

#[test]
fn device_conversion_matches_offline_from_the_very_first_frame() {
    for (from, to) in [(48_000, 44_100), (44_100, 48_000), (192_000, 48_000)] {
        let block = 128;
        let bound = (block as f64 * f64::from(to) / f64::from(from)).ceil() as usize;
        let mut pair = ResamplerPair::new(f64::from(from), f64::from(to), block, bound);
        let mut left = vec![0.; 2048];
        let mut right = left.clone();
        left[0] = 0.875;
        right[1] = -0.625;
        left[2047] = -0.25;
        right[2046] = 0.125;
        let expected_l = oxitone_samples::resample::resample_channel(&left, from, to);
        let expected_r = oxitone_samples::resample::resample_channel(&right, from, to);
        left.resize(4096, 0.);
        right.resize(4096, 0.);
        let mut got = Vec::new();
        let mut scratch = vec![0.; (bound + 8) * 2];
        for (l, r) in left.chunks(block).zip(right.chunks(block)) {
            let n = pair.process_block(
                l,
                r,
                &mut scratch,
                super::layout::DeviceLayout::new(2, None),
            );
            got.extend_from_slice(&scratch[..2 * n]);
        }
        for i in 0..expected_l.len() {
            assert_eq!(
                [got[2 * i], got[2 * i + 1]],
                [expected_l[i], expected_r[i]],
                "{from}→{to} frame {i}"
            );
        }
    }
}

#[test]
fn fractional_ring_survives_back_to_back_pulls_without_skipping_samples() {
    // 160 project blocks map to 147 device slices. Exercise two complete
    // phase cycles with the default four-block horizon and no OS clock.
    let info = oxitone_io_macos::StreamInfo {
        device: 0,
        sample_rate: 44_100.,
        frames_per_slice: 128,
        max_frames_per_slice: 128,
        channels: 2,
        preferred_stereo: None,
        device_latency_frames: 24,
        safety_offset_frames: 10,
        rate_adapted: false,
        diagnostics: Vec::new(),
    };
    let (ring, src, bound) =
        super::conversion::build_chain(&info, &super::RealtimeConfig::default(), 48_000., 128);
    let (commands, events, callback_events, counters, mirror) = fresh_queues();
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
        super::layout::DeviceLayout::new(2, None),
        bound,
    );
    let mut pull = super::worker::make_buffered_pull(
        ring.clone(),
        counters.clone(),
        callback_events,
        mirror,
        None,
    );
    let mut actual = vec![0.; 294 * 128 * 2];
    let (bursts, remainder) = actual.as_chunks_mut::<512>();
    assert_eq!(bursts.len(), 147);
    assert!(remainder.is_empty());
    for burst in bursts {
        let mut blocks = 0;
        while worker.has_render_capacity() {
            worker.render_block();
            blocks += 1;
            assert!(blocks <= 6, "producer did not fill the ring");
        }
        for slice in burst.as_chunks_mut::<256>().0 {
            pull(slice);
        }
    }
    assert_eq!(counters.xruns.load(std::sync::atomic::Ordering::Relaxed), 0);
    assert!(actual.iter().any(|sample| sample.abs() > 0.01));

    // Supply extra source frames so offline tail padding cannot affect
    // the comparison, including the final fractional device block.
    let mut graph = compile_graph();
    let mut left = vec![0.; 324 * 128];
    let mut right = left.clone();
    for (l, r) in left.chunks_mut(128).zip(right.chunks_mut(128)) {
        graph.process_block(l, r);
    }
    for (channel, input) in [left, right].iter().enumerate() {
        let expected = oxitone_samples::resample::resample_channel(input, 48_000, 44_100);
        for (frame, stereo) in actual.as_chunks::<2>().0.iter().enumerate() {
            assert_eq!(
                stereo[channel], expected[frame],
                "frame {frame}, channel {channel}"
            );
        }
    }
}
