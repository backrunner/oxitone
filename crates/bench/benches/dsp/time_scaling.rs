//! Output throughput for resampling, half-band oversampling and time stretch.
use super::{noise_buffer, FRAMES, SEED};
use criterion::{Criterion, Throughput};
use oxitone_core::wire::ResampleQuality;
use oxitone_dsp::oversample::{Oversampler2x, Oversampler4x};
use oxitone_dsp::resample::{FixedRatePlan, SincResampler, VarispeedReader};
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
    let right = noise_buffer(SEED + 1, FRAMES);
    for (label, rate) in [
        ("pitch_down", 0.9409_f64),
        ("pitch_up", 1.0555),
        ("octave", 2.),
    ] {
        let produced = FRAMES as f64 / rate;
        group.throughput(Throughput::Elements(produced.round() as u64));
        for mode in ["paired", "independent"] {
            group.bench_function(format!("stereo_{label}_{mode}"), |b| {
                let mut readers = std::array::from_fn(|_| {
                    let mut reader = VarispeedReader::new(4., FRAMES, 48_000., 1.);
                    reader.prime_zeros(1024, rate);
                    reader
                });
                let mut out_l = vec![0.; produced.ceil() as usize + 8];
                let mut out_r = out_l.clone();
                b.iter(|| {
                    let [l, r] = if mode == "paired" {
                        VarispeedReader::process_stereo(
                            &mut readers,
                            [black_box(&input), black_box(&right)],
                            [black_box(&mut out_l), black_box(&mut out_r)],
                        )
                    } else {
                        [
                            readers[0].process(black_box(&input), black_box(&mut out_l)),
                            readers[1].process(black_box(&right), black_box(&mut out_r)),
                        ]
                    };
                    assert_eq!(l, r);
                    assert_eq!(l.consumed, FRAMES);
                    black_box(l.produced)
                });
            });
        }
    }
    for (from, to) in [
        (48_000, 44_100),
        (44_100, 48_000),
        (192_000, 48_000),
        (48_000, 192_000),
    ] {
        let produced = FRAMES as f64 * f64::from(to) / f64::from(from);
        group.throughput(Throughput::Elements(produced.round() as u64));
        for (taps, quality) in [
            (64, ResampleQuality::Sinc64),
            (256, ResampleQuality::Sinc256),
            (512, ResampleQuality::Sinc512),
        ] {
            group.bench_function(format!("fixed{taps}_{from}_to_{to}"), |b| {
                let plan = FixedRatePlan::new(quality, f64::from(from), f64::from(to));
                let mut rs = plan.channel(FRAMES);
                let mut out = vec![0.0f32; produced.ceil() as usize + 8];
                b.iter(|| {
                    let done = rs.process(black_box(&input), black_box(&mut out));
                    assert_eq!(done.consumed, FRAMES);
                    black_box(done.produced)
                });
            });
        }
    }
    group.finish();
}

pub(super) fn bench_oversampling(c: &mut Criterion) {
    let mut group = c.benchmark_group("dsp/oversample");
    let input = noise_buffer(SEED, 128);
    group.throughput(Throughput::Elements(input.len() as u64));
    group.bench_function("roundtrip_2x", |b| {
        let mut stage = Oversampler2x::new(input.len());
        b.iter(|| {
            black_box(stage.process_roundtrip(black_box(&input), &mut |_| {}));
        });
    });
    group.bench_function("roundtrip_4x", |b| {
        let mut stage = Oversampler4x::new(input.len());
        b.iter(|| {
            black_box(stage.process(black_box(&input), true, &mut |_| {}));
        });
    });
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
