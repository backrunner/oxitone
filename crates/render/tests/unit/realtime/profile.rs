//! Release-only measurements around the real pull closures, with a
//! deterministic local producer. Never creates a HAL device or a sink.
use super::{
    conversion::build_chain,
    direct::DirectCore,
    layout::DeviceLayout,
    ring::{SpscQueue, WorkerWake},
    tests::{compile_graph, fresh_queues},
    worker::{make_buffered_pull, PullWake, WorkerCore},
    RealtimeConfig,
};
use std::{
    hint::black_box,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Instant,
};

fn graph() -> Box<crate::RenderGraph> {
    let mut g = compile_graph();
    g.transport_mut().play_from(0, Some((0, 24_000)));
    g
}

fn report(label: &str, values: &mut [u64]) {
    values.sort_unstable();
    let p = |n: usize| values[(values.len() * n).div_ceil(100) - 1];
    eprintln!(
        "{label}: {} runs, p95={} ns, p99={} ns, max={} ns",
        values.len(),
        p(95),
        p(99),
        p(100)
    );
}

#[test]
#[ignore = "release timing probe, no device"]
fn profile_simulated_callbacks() {
    const COUNT: usize = 8192;
    let mut output = [0.; 256];
    let layout = DeviceLayout::new(2, None);
    let (commands, events, _, counters, mirror) = fresh_queues();
    let mut direct = DirectCore::new(
        graph(),
        Arc::new(Mutex::new(None)),
        commands,
        Arc::new(SpscQueue::new(16)),
        events,
        counters.clone(),
        mirror,
        layout,
    );
    let mut elapsed = Vec::with_capacity(COUNT);
    for _ in 0..COUNT {
        let start = Instant::now();
        direct.pull(black_box(&mut output));
        elapsed.push(start.elapsed().as_nanos() as u64);
    }
    report("48k direct, 128 frames", &mut elapsed);
    assert_eq!(counters.xruns.load(Ordering::Relaxed), 0);

    for rate in [48_000., 44_100., 96_000., 192_000.] {
        let info = oxitone_io_macos::StreamInfo {
            device: 0,
            sample_rate: rate,
            frames_per_slice: 128,
            max_frames_per_slice: 128,
            channels: 2,
            preferred_stereo: None,
            device_latency_frames: 0,
            safety_offset_frames: 0,
            rate_adapted: false,
            diagnostics: Vec::new(),
        };
        let (ring, src, bound) = build_chain(&info, &RealtimeConfig::default(), 48_000., 128);
        let (commands, events, callback_events, counters, mirror) = fresh_queues();
        // Exercise the production wake check. The producer runs synchronously
        // here, so this measures no operating-system unpark or thread handoff.
        let wake = PullWake::new(&Arc::new(WorkerWake::new()), bound, src.as_deref());
        let mut worker = WorkerCore::new(
            graph(),
            ring.clone(),
            src,
            commands,
            Arc::new(SpscQueue::new(16)),
            Arc::new(AtomicBool::new(false)),
            events,
            counters.clone(),
            mirror.clone(),
            Arc::new(Mutex::new(None)),
            layout,
            bound,
        );
        let mut pull = make_buffered_pull(
            ring.clone(),
            counters.clone(),
            callback_events,
            mirror,
            Some(wake),
        );
        let mut blocks = Vec::with_capacity(COUNT * 2);
        elapsed.clear();
        for _ in 0..COUNT {
            while ring.available_to_read_frames() < 128 {
                assert!(worker.has_render_capacity());
                let start = Instant::now();
                worker.render_block();
                blocks.push(start.elapsed().as_nanos() as u64);
                assert!(blocks.len() < COUNT * 2);
            }
            let start = Instant::now();
            pull(black_box(&mut output));
            elapsed.push(start.elapsed().as_nanos() as u64);
            assert!(output.iter().all(|x| x.is_finite()));
        }
        report(
            &format!("48k -> {rate} worker, 128 project frames"),
            &mut blocks,
        );
        report(
            &format!("{rate} buffered callback, 128 device frames"),
            &mut elapsed,
        );
        assert_eq!(counters.xruns.load(Ordering::Relaxed), 0);
    }
}
