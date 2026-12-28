//! `dsp/*` — per-sample throughput of the DSP primitives
//! (05-performance-and-benchmarks.md), plus the denormal corpus: decaying
//! tails that cross the f32 subnormal boundary must show no performance
//! cliff (FTZ/DAZ + per-sample guards in `oxitone_dsp::ftz`).
//!
//! All inputs are fixed-seed and preallocated; criterion's warmup covers
//! the warmup requirement. Throughput is samples/sec unless noted.

#[path = "dsp/reverb.rs"]
mod reverb;
use reverb::bench_reverb_denormal;
#[path = "dsp/time_scaling.rs"]
mod time_scaling;
use time_scaling::{bench_oversampling, bench_resampler, bench_wsola};

use criterion::{criterion_group, criterion_main, BatchSize, Criterion, Throughput};
use std::hint::black_box;

use oxitone_dsp::biquad::{design, Biquad, BiquadF64, BiquadKind};
use oxitone_dsp::envelope::Adsr;
use oxitone_dsp::ftz;
use oxitone_dsp::meter::{self, Meter};
use oxitone_dsp::oscillator::{Oscillator, Waveform, Wavetable, WavetableReader};

use oxitone_bench::common::{noise_buffer, SAMPLE_RATE, SEED};
use oxitone_bench::denormal::denormal_tail;

const FRAMES: usize = 4096;
const SR: f64 = SAMPLE_RATE as f64;

fn bench_oscillator(c: &mut Criterion) {
    let mut group = c.benchmark_group("dsp/oscillator");
    group.throughput(Throughput::Elements(FRAMES as u64));
    let mut out = vec![0.0f32; FRAMES];
    for (name, wf) in [
        ("sine", Waveform::Sine),
        ("saw_polyblep", Waveform::Saw),
        ("square_polyblep", Waveform::Square),
        ("triangle", Waveform::Triangle),
    ] {
        group.bench_function(name, |b| {
            let mut osc = Oscillator::new();
            b.iter(|| osc.render(wf, black_box(440.0), SR, black_box(&mut out)));
        });
    }
    // Mip-mapped wavetable read (the WavetableSynth voice hot path).
    let base: Vec<f32> = (0..2048)
        .map(|i| (core::f64::consts::TAU * i as f64 / 2048.0).sin() as f32)
        .collect();
    let table = Wavetable::new(&base, 6, SR);
    group.bench_function("wavetable_mip", |b| {
        let mut reader = WavetableReader::new();
        reader.prepare(&table, 440.0);
        b.iter(|| reader.render(black_box(&table), black_box(440.0), black_box(&mut out)));
    });
    group.finish();
}

fn bench_envelope(c: &mut Criterion) {
    let mut group = c.benchmark_group("dsp/envelope");
    group.throughput(Throughput::Elements(FRAMES as u64));
    let mut out = vec![0.0f32; FRAMES];

    group.bench_function("adsr_sustain", |b| {
        let mut env = Adsr::new(SR);
        env.set_params(0.001, 0.05, 0.7, 0.2);
        env.note_on();
        for _ in 0..SAMPLE_RATE {
            env.next_sample();
        }
        b.iter(|| env.process(black_box(&mut out)));
    });
    group.bench_function("adsr_attack_decay", |b| {
        b.iter_batched(
            || {
                let mut env = Adsr::new(SR);
                env.set_params(0.02, 0.06, 0.7, 0.2);
                env.note_on();
                env
            },
            |mut env| env.process(black_box(&mut out)),
            BatchSize::SmallInput,
        );
    });
    group.finish();
}

fn bench_biquad(c: &mut Criterion) {
    let _guard = ftz::FtzGuard::new();
    let mut group = c.benchmark_group("dsp/biquad");
    group.throughput(Throughput::Elements(FRAMES as u64));
    let coeffs = design(BiquadKind::Lowpass, SR, 1_000.0, 0.707, 0.0);
    let input = noise_buffer(SEED, FRAMES);

    group.bench_function("lowpass_f32_state", |b| {
        let mut bq = Biquad::new(coeffs);
        b.iter_batched(
            || input.clone(),
            |mut buf| {
                bq.process(black_box(&mut buf));
                buf
            },
            BatchSize::SmallInput,
        );
    });
    group.bench_function("lowpass_f64_state", |b| {
        let mut bq = BiquadF64::new(coeffs);
        b.iter_batched(
            || input.clone(),
            |mut buf| {
                bq.process(black_box(&mut buf));
                buf
            },
            BatchSize::SmallInput,
        );
    });

    // Use distinct case names. Previous fixtures stopped above the
    // subnormal range. Both state widths see the same input under the
    // thread's realtime FTZ/DAZ settings.
    let tail = denormal_tail(FRAMES);
    group.bench_function("half_subnormal_f32_state", |b| {
        let mut bq = Biquad::new(coeffs);
        b.iter_batched(
            || tail.clone(),
            |mut buf| {
                bq.process(black_box(&mut buf));
                buf
            },
            BatchSize::SmallInput,
        );
    });
    group.bench_function("half_subnormal_f64_state", |b| {
        let mut bq = BiquadF64::new(coeffs);
        b.iter_batched(
            || tail.clone(),
            |mut buf| {
                bq.process(black_box(&mut buf));
                buf
            },
            BatchSize::SmallInput,
        );
    });
    group.finish();
}

fn bench_meter(c: &mut Criterion) {
    let mut group = c.benchmark_group("dsp/meter");
    group.throughput(Throughput::Elements(FRAMES as u64));
    let buf = noise_buffer(SEED, FRAMES);
    group.bench_function("peak", |b| {
        b.iter(|| black_box(meter::peak(black_box(&buf))))
    });
    group.bench_function("rms", |b| b.iter(|| black_box(meter::rms(black_box(&buf)))));
    group.bench_function("meter_add_block", |b| {
        let mut m = Meter::new();
        b.iter(|| m.add_block(black_box(&buf)));
    });
    for rate in [11_025, 48_000] {
        group.bench_function(format!("loudness_stereo_{rate}"), |b| {
            let mut meter = meter::LoudnessAccumulator::new(rate);
            b.iter(|| {
                for (&l, &r) in black_box(&buf).iter().zip(buf.iter().rev()) {
                    if let Some(hop) = meter.add_frame(l, r) {
                        black_box(hop);
                    }
                }
            });
        });
    }
    group.bench_function("delivery_peak_4x", |b| {
        let mut m = meter::DeliveryPeakMeter::new();
        b.iter(|| {
            m.add_block(black_box(&buf));
            black_box(m.finish_channel())
        });
    });
    group.finish();
}

fn bench_ftz(c: &mut Criterion) {
    let mut group = c.benchmark_group("dsp/ftz");
    group.throughput(Throughput::Elements(FRAMES as u64));
    let tail = denormal_tail(FRAMES);
    group.bench_function("flush_mixed_f32_tail", |b| {
        b.iter_batched(
            || tail.clone(),
            |mut buf| {
                for x in buf.iter_mut() {
                    *x = ftz::flush_denormal(*x);
                }
                buf
            },
            BatchSize::SmallInput,
        );
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_oscillator,
    bench_envelope,
    bench_biquad,
    bench_resampler,
    bench_oversampling,
    bench_wsola,
    bench_meter,
    bench_ftz,
    bench_reverb_denormal
);
criterion_main!(benches);
