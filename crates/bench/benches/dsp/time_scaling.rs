//! Output throughput for fixed-rate resampling and time stretch.
use super::{noise_buffer, FRAMES, SEED};
use criterion::{Criterion, Throughput};
use oxitone_dsp::resample::{FixedRatePlan, SincResampler};
use oxitone_dsp::wsola::Wsola;
use std::hint::black_box;

pub(super) fn bench_resampler(c: &mut Criterion) {
    let mut group = c.benchmark_group("dsp/resampler");
    let input = noise_buffer(SEED, FRAMES);
    for (label, step) in [
        ("2x", 0.5f64),
        ("unity", 1.0),
        ("half", 2.0),
        ("44k1_to_48k", 44_100.0 / 48_000.0),
        ("48k_to_44k1", 48_000.0 / 44_100.0),
    ] {
        let produced = FRAMES as f64 / step;
        let out_len = produced.ceil() as usize + 8;
        // Throughput in produced (output) samples per call.
        group.throughput(Throughput::Elements(produced.round() as u64));
        group.bench_function(format!("sinc256_{label}"), |b| {
            let mut rs = SincResampler::new(2.0, FRAMES);
            let mut out = vec![0.0f32; out_len];
            b.iter(|| {
                let done = rs.process(black_box(&input), black_box(&mut out), step);
                assert_eq!(done.consumed, FRAMES);
                black_box(done.produced)
            });
        });
    }
    for (from, to) in [
        (48_000, 44_100),
        (44_100, 48_000),
        (192_000, 48_000),
        (48_000, 192_000),
    ] {
        let produced = FRAMES as f64 * f64::from(to) / f64::from(from);
        group.throughput(Throughput::Elements(produced.round() as u64));
        group.bench_function(format!("fixed256_{from}_to_{to}"), |b| {
            let plan = FixedRatePlan::new(Default::default(), f64::from(from), f64::from(to));
            let mut rs = plan.channel(FRAMES);
            let mut out = vec![0.0f32; produced.ceil() as usize + 8];
            b.iter(|| {
                let done = rs.process(black_box(&input), black_box(&mut out));
                assert_eq!(done.consumed, FRAMES);
                black_box(done.produced)
            });
        });
    }
    group.finish();
}

pub(super) fn bench_wsola(c: &mut Criterion) {
    let mut group = c.benchmark_group("dsp/wsola");
    // Burst-train content keeps the correlation search representative.
    let input = noise_buffer(SEED ^ 0xA5, 1024);
    for ratio in [0.75f64, 1.5] {
        let out_len = (1024.0 * ratio) as usize + 2 * oxitone_dsp::wsola::DEFAULT_WINDOW;
        group.throughput(Throughput::Elements(1024));
        group.bench_function(format!("ratio_{ratio}"), |b| {
            let mut wsola = Wsola::new(oxitone_dsp::wsola::DEFAULT_WINDOW, 1024);
            let mut out = vec![0.0f32; out_len];
            b.iter(|| {
                let done = wsola
                    .process(black_box(&input), black_box(&mut out), ratio)
                    .unwrap();
                black_box(done.produced)
            });
        });
    }
    group.finish();
}
