//! Offline per-block timing of the eight-voice Rust processor. No device or host adapter.
use std::hint::black_box;
use std::time::Instant;

use oxitone_bitwave::Bitwave;
use oxitone_plugin::{NoteEvent, NoteEventKind, OxiParameterEventV1, Plugin, ProcessBlock};

fn main() {
    for frames in [64, 128, 256] {
        for (mode, warmth, crush) in [("clean", 0.0, 0.0), ("analog + crush", 0.85, 0.7)] {
            let mut synth = Bitwave::default();
            synth.prepare(48000.0, frames as u32).unwrap();
            let mut left = vec![0.0; frames];
            let mut right = vec![0.0; frames];
            let notes = [36, 48, 52, 55, 59, 62, 67, 72].map(|pitch| NoteEvent {
                frame_offset: 0,
                kind: NoteEventKind::NoteOn,
                pitch,
                velocity: 0.7,
                event_token: pitch.into(),
            });
            let param = |name: &str, value| OxiParameterEventV1 {
                frame_offset: 0,
                parameter_index: Bitwave::META
                    .params_slice()
                    .iter()
                    .position(|p| p.id().to_bytes() == name.as_bytes())
                    .unwrap() as u32,
                value,
            };
            let mut events = [
                param("noise", 0.25),
                param("arp", 3.0),
                param("sweep", 12.0),
                param("warmth", warmth),
                param("crush", crush),
            ];
            let mut times = Vec::with_capacity(10_000);
            for i in 0..10_500 {
                events[0].value = if i % 2 == 0 { 0.25 } else { 0.26 };
                let mut block = ProcessBlock {
                    frames,
                    sample_rate: 48000.0,
                    inputs: &[],
                    outputs: &mut [&mut left, &mut right],
                    sidechain: None,
                    parameters: &events,
                    notes: if i % 128 == 0 { &notes } else { &[] },
                    transport: None,
                };
                let start = Instant::now();
                synth.process(black_box(&mut block)).unwrap();
                let elapsed = start.elapsed().as_nanos() as f64 / 1000.0;
                black_box(&left);
                if i >= 500 {
                    times.push(elapsed);
                }
            }
            times.sort_unstable_by(f64::total_cmp);
            println!("Bitwave {mode} 48 kHz / {frames} frames, 8 voices: p50 {:.2} µs, p95 {:.2} µs, p99 {:.2} µs, max {:.2} µs",
            times[4999], times[9499], times[9899], times[9999]);
        }
    }
}
