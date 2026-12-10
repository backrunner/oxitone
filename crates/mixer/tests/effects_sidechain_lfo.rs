//! Tests for external sidechain limiting and periodic LFO ducking on
//! `oxitone.compressor` and `oxitone.limiter`.
#[path = "../../render/tests/common/allocations.rs"]
mod allocations;

use oxitone_graph::abi::{HostContext, ParameterEvent, PluginInstance, ProcessContext};
use oxitone_mixer::builtin_effect_plugins;
use std::f64::consts::TAU;

const SR: f64 = 48_000.0;
const BLOCK: u32 = 128;

fn create_prepared(id: &str, params: &[(&str, f64)]) -> Box<dyn PluginInstance> {
    let plugin = builtin_effect_plugins()
        .into_iter()
        .find(|p| p.descriptor().plugin_id == id)
        .unwrap();
    let mut instance = plugin.create(&HostContext {
        sample_rate: SR,
        max_block_size: BLOCK,
    });
    instance.prepare(SR, BLOCK);
    let events: Vec<ParameterEvent<'_>> = params
        .iter()
        .map(|(pid, value)| ParameterEvent {
            frame_offset: 0,
            parameter_id: pid,
            value: *value,
        })
        .collect();
    let (mut out_l, mut out_r) = ([0.0f32; BLOCK as usize], [0.0f32; BLOCK as usize]);
    let zero = [0.0f32; BLOCK as usize];
    instance.process(&mut ProcessContext {
        frames: 0,
        sample_rate: SR,
        inputs: &[&zero, &zero],
        outputs: &mut [&mut out_l, &mut out_r],
        note_events: &[],
        parameter_events: &events,
        sidechain: None,
        transport: None,
    });
    instance.reset();
    instance
}

fn process_blocks(
    instance: &mut dyn PluginInstance,
    in_l: &[f32],
    in_r: &[f32],
    sc: Option<(&[f32], &[f32])>,
    block_size: usize,
) -> (Vec<f32>, Vec<f32>) {
    let len = in_l.len();
    let (mut out_l, mut out_r) = (vec![0.0f32; len], vec![0.0f32; len]);
    let mut offset = 0;
    while offset < len {
        let frames = block_size.min(len - offset);
        let inputs = [
            &in_l[offset..offset + frames],
            &in_r[offset..offset + frames],
        ];
        let (ol, or) = (
            &mut out_l[offset..offset + frames],
            &mut out_r[offset..offset + frames],
        );
        let sc_arr =
            sc.map(|(sl, sr)| [&sl[offset..offset + frames], &sr[offset..offset + frames]]);
        instance.process(&mut ProcessContext {
            frames,
            sample_rate: SR,
            inputs: &inputs,
            outputs: &mut [ol, or],
            note_events: &[],
            parameter_events: &[],
            sidechain: sc_arr.as_ref().map(|a| &a[..]),
            transport: None,
        });
        offset += frames;
    }
    (out_l, out_r)
}

fn rms(buf: &[f32]) -> f64 {
    (buf.iter().map(|&x| (x as f64).powi(2)).sum::<f64>() / buf.len().max(1) as f64).sqrt()
}

fn sine(freq: f64, amp: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| amp * (TAU * freq * i as f64 / SR).sin() as f32)
        .collect()
}

#[test]
fn limiter_external_sidechain_ducks_purely_from_sidechain_with_gain_and_highpass() {
    let main = sine(440., 0.8, 8192);
    let silent_sc = vec![0.0f32; 8192];
    let hot_sc = sine(1000., 0.8, 8192);
    let sub_sc = sine(30., 0.9, 8192);

    // Routed silent sidechain must yield unity gain (no limiting from main signal).
    let mut silent = create_prepared(
        "oxitone.limiter",
        &[("ceilingDb", -12.0), ("releaseMs", 50.0)],
    );
    let (silent_out, _) = process_blocks(
        silent.as_mut(),
        &main,
        &main,
        Some((&silent_sc, &silent_sc)),
        128,
    );
    let latency = silent.latency_frames() as usize;
    assert!((rms(&silent_out[4096..]) - rms(&main[4096 - latency..8192 - latency])).abs() < 0.01);

    // Hot external sidechain must duck main signal according to ceilingDb and sidechainGainDb.
    let mut ducked = create_prepared(
        "oxitone.limiter",
        &[
            ("ceilingDb", -12.0),
            ("releaseMs", 50.0),
            ("sidechainGainDb", 6.0),
        ],
    );
    let (ducked_out, _) =
        process_blocks(ducked.as_mut(), &main, &main, Some((&hot_sc, &hot_sc)), 128);
    assert!(rms(&ducked_out[4096..]) < rms(&silent_out[4096..]) * 0.25);

    // Highpass rejects 30 Hz sidechain energy when set to 500 Hz, but passes 1000 Hz.
    let mut hp_low = create_prepared(
        "oxitone.limiter",
        &[("ceilingDb", -12.0), ("sidechainHighpassHz", 500.0)],
    );
    let (hp_sub_out, _) =
        process_blocks(hp_low.as_mut(), &main, &main, Some((&sub_sc, &sub_sc)), 128);
    hp_low.reset();
    let (hp_hot_out, _) =
        process_blocks(hp_low.as_mut(), &main, &main, Some((&hot_sc, &hot_sc)), 128);
    assert!(rms(&hp_sub_out[4096..]) > rms(&hp_hot_out[4096..]) * 2.5);
}

#[test]
fn periodic_lfo_ducking_works_across_shapes_phases_and_zero_allocations() {
    let input = sine(1000., 0.35, 24_000);
    for id in ["oxitone.compressor", "oxitone.limiter"] {
        // Default lfoDepth=0 is bit-identical to explicit lfoDepth=0.
        let mut base = create_prepared(id, &[]);
        let mut depth_zero = create_prepared(id, &[("lfoDepth", 0.0), ("rateSeconds", 0.1)]);
        let (out_base, _) = process_blocks(base.as_mut(), &input, &input, None, 128);
        let (out_zero, _) = process_blocks(depth_zero.as_mut(), &input, &input, None, 128);
        assert_eq!(out_base, out_zero, "{id}: lfoDepth=0 must match baseline");

        // All 4 shapes duck at cycle start (or shifted with lfoPhase=0.5) and recover by end.
        for shape in [0.0, 1.0, 2.0, 3.0] {
            let mut lfo = create_prepared(
                id,
                &[
                    ("thresholdDb", 0.0),
                    ("ceilingDb", 0.0),
                    ("rateSeconds", 0.2),
                    ("lfoDepth", 1.0),
                    ("lfoShape", shape),
                    ("lfoPhase", 0.0),
                ]
                .into_iter()
                .filter(|(k, _)| {
                    if id == "oxitone.compressor" {
                        *k != "ceilingDb"
                    } else {
                        *k != "thresholdDb"
                    }
                })
                .collect::<Vec<_>>(),
            );
            let latency = lfo.latency_frames() as usize;
            let (out_a, _) = process_blocks(lfo.as_mut(), &input, &input, None, 128);
            let duck_start = rms(&out_a[latency + 100..latency + 600]);
            let duck_end = rms(&out_a[latency + 4850..latency + 5650]);
            assert!(
                duck_start < duck_end * 0.3,
                "{id} shape {shape}: expected dip at cycle start ({duck_start}) vs recovery ({duck_end})"
            );

            // Reset reproduces identical cycle determinism.
            lfo.reset();
            let (out_b, _) = process_blocks(lfo.as_mut(), &input, &input, None, 128);
            assert_eq!(out_a, out_b, "{id} shape {shape} determinism");
        }

        // lfoPhase=0.5 shifts the dip to mid-cycle.
        let mut shifted = create_prepared(
            id,
            &[
                ("rateSeconds", 0.2),
                ("lfoDepth", 1.0),
                ("lfoShape", 3.0),
                ("lfoPhase", 0.5),
            ],
        );
        let latency = shifted.latency_frames() as usize;
        let (out_shifted, _) = process_blocks(shifted.as_mut(), &input, &input, None, 128);
        assert!(
            rms(&out_shifted[latency + 200..latency + 2000])
                > rms(&out_shifted[latency + 5200..latency + 7000]) * 5.0
        );

        // Zero allocations during processing and reset, including oversized blocks for limiter.
        let (mut ol, mut or) = ([0.0f32; 512], [0.0f32; 512]);
        let (il, ir) = (&input[..512], &input[..512]);
        let allocs = allocations::count(|| {
            shifted.process(&mut ProcessContext {
                frames: 512,
                sample_rate: SR,
                inputs: &[il, ir],
                outputs: &mut [&mut ol, &mut or],
                note_events: &[],
                parameter_events: &[],
                sidechain: Some(&[il, ir]),
                transport: None,
            });
            shifted.reset();
        });
        assert_eq!(allocs, (0, 0), "{id}: zero allocations in process/reset");
    }
}
