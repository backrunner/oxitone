//! Offline per-block timing of the six-stage stereo Patina processor. No audio device.
use std::hint::black_box;
use std::time::Instant;

use oxitone_patina::Patina;
use oxitone_plugin::{OxiParameterEventV1, Plugin, ProcessBlock};

fn main() {
    for frames in [64, 128, 256] {
        let mut fx = Patina::default();
        fx.prepare(48_000.0, frames as u32).unwrap();
        let in_l: Vec<f32> = (0..frames)
            .map(|n| (n as f32 * 0.11).sin() * 0.55)
            .collect();
        let in_r: Vec<f32> = (0..frames)
            .map(|n| (n as f32 * 0.09 + 0.4).cos() * 0.55)
            .collect();
        let mut out_l = vec![0.0f32; frames];
        let mut out_r = vec![0.0f32; frames];

        let param = |name: &str, value| OxiParameterEventV1 {
            frame_offset: 0,
            parameter_index: Patina::META
                .params_slice()
                .iter()
                .position(|p| p.id().to_bytes() == name.as_bytes())
                .unwrap() as u32,
            value,
        };
        let mut events = [
            param("driveDb", 11.0),
            param("digitalMix", 0.45),
            param("bits", 10.0),
            param("rateHz", 18_000.0),
            param("jitter", 0.2),
            param("wow", 0.25),
            param("flutter", 0.15),
            param("dropout", 0.25),
            param("timbreProfile", 2.0),
            param("noiseLevel", 0.22),
        ];

        let mut times = Vec::with_capacity(10_000);
        for i in 0..10_500 {
            events[0].value = if i % 2 == 0 { 11.0 } else { 11.1 };
            let mut block = ProcessBlock {
                frames,
                sample_rate: 48_000.0,
                inputs: &[&in_l, &in_r],
                outputs: &mut [&mut out_l, &mut out_r],
                sidechain: None,
                parameters: &events,
                notes: &[],
                transport: None,
            };
            let start = Instant::now();
            fx.process(black_box(&mut block)).unwrap();
            let elapsed = start.elapsed().as_nanos() as f64 / 1000.0;
            black_box(&out_l);
            if i >= 500 {
                times.push(elapsed);
            }
        }
        times.sort_unstable_by(f64::total_cmp);
        println!(
            "Patina 48 kHz / {frames} frames, 6 stages active: p50 {:.2} µs, p95 {:.2} µs, p99 {:.2} µs, max {:.2} µs",
            times[4999], times[9499], times[9899], times[9999]
        );
    }
}
