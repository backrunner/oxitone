//! Creation-time parameter snapping, non-finite recovery, and cross-rate invariance tests.

use std::collections::BTreeMap;

use oxitone_core::wire::ResampleQuality;
use oxitone_graph::abi::{HostContext, ParameterEvent, PluginInstance, ProcessContext};
use oxitone_graph::{CreateContext, PluginResources};
use oxitone_mixer::builtin_effect_plugins;

const SR: f64 = 48_000.0;
const BLOCK: u32 = 128;

fn host() -> HostContext {
    HostContext {
        sample_rate: SR,
        max_block_size: BLOCK,
    }
}

fn render(instance: &mut dyn PluginInstance, blocks: usize) -> Vec<f32> {
    let frames = BLOCK as usize;
    let in_l: Vec<f32> = (0..frames)
        .map(|i| 0.5 * (i as f32 * 1000.0 * 2.0 * core::f32::consts::PI / SR as f32).sin())
        .collect();
    let in_r = in_l.clone();
    let mut rendered = Vec::with_capacity(blocks * frames);
    for _ in 0..blocks {
        let mut out_l = vec![0.0f32; frames];
        let mut out_r = vec![0.0f32; frames];
        let inputs: [&[f32]; 2] = [&in_l, &in_r];
        let mut outputs: [&mut [f32]; 2] = [&mut out_l, &mut out_r];
        instance.process(&mut ProcessContext {
            frames,
            sample_rate: SR,
            inputs: &inputs,
            outputs: &mut outputs,
            note_events: &[],
            parameter_events: &[],
            sidechain: None,
            transport: None,
        });
        rendered.extend_from_slice(&out_l);
    }
    rendered
}

#[test]
fn every_effect_snaps_initial_parameters_at_creation_and_recovers_from_non_finite_audio() {
    for plugin in builtin_effect_plugins() {
        let desc = plugin.descriptor();
        let id = desc.plugin_id.as_str();
        assert!(desc.capabilities.initial_params_in_create, "{id}");

        let mut params = BTreeMap::new();
        for spec in &desc.parameters {
            params.insert(spec.id.clone(), spec.min + 0.35 * (spec.max - spec.min));
        }
        if id == "oxitone.delay" {
            params.insert("timeSeconds".into(), 0.002);
        }

        let h = host();
        let mut instance = plugin
            .try_create_v3(&CreateContext {
                host: &h,
                resample_quality: ResampleQuality::Sinc256,
                parameters: &params,
                state: None,
                resources: &PluginResources::new(),
                callbacks: None,
            })
            .unwrap_or_else(|e| panic!("{id} try_create_v3 failed: {e}"));
        assert!(instance.initial_parameters_applied(), "{id}");

        let initial_run = render(&mut *instance, 4);
        instance.reset();
        let post_reset_run = render(&mut *instance, 4);
        for (i, (a, b)) in initial_run.iter().zip(post_reset_run.iter()).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "{id} glided at sample {i}");
        }

        instance.reset();
        let mut bad_in = [0.25f32; BLOCK as usize];
        bad_in[0] = f32::NAN;
        bad_in[1] = f32::INFINITY;
        bad_in[2] = f32::NEG_INFINITY;
        let sc_ref: [&[f32]; 2] = [&bad_in, &bad_in];
        let mut out_l = [0.0f32; BLOCK as usize];
        let mut out_r = [0.0f32; BLOCK as usize];
        instance.process(&mut ProcessContext {
            frames: BLOCK as usize,
            sample_rate: SR,
            inputs: &[&bad_in, &bad_in],
            outputs: &mut [&mut out_l, &mut out_r],
            note_events: &[],
            parameter_events: &[],
            sidechain: desc.capabilities.sidechain_input.then_some(&sc_ref[..]),
            transport: None,
        });
        assert!(
            out_l.iter().chain(&out_r).all(|v| v.is_finite()),
            "{id} non-finite output"
        );
        let recovered = render(&mut *instance, 8);
        assert!(
            recovered.iter().all(|v| v.is_finite()),
            "{id} latched non-finite state"
        );
    }
}

#[test]
fn enabling_transient_adaa_soft_clip_on_live_audio_has_no_half_amplitude_step() {
    for id in ["oxitone.transient-shaper", "oxitone.multiband-transient"] {
        let plugin = builtin_effect_plugins()
            .into_iter()
            .find(|p| p.descriptor().plugin_id == id)
            .unwrap();
        let mut inst = plugin.create(&host());
        inst.prepare(SR, BLOCK);
        let steady_in = [0.5f32; BLOCK as usize];
        let mut out_l = [0.0f32; BLOCK as usize];
        let mut out_r = [0.0f32; BLOCK as usize];
        for _ in 0..8 {
            inst.process(&mut ProcessContext {
                frames: BLOCK as usize,
                sample_rate: SR,
                inputs: &[&steady_in, &steady_in],
                outputs: &mut [&mut out_l, &mut out_r],
                note_events: &[],
                parameter_events: &[],
                sidechain: None,
                transport: None,
            });
        }
        let before = out_l[BLOCK as usize - 1];
        let ev = [ParameterEvent {
            frame_offset: 0,
            parameter_id: "clip",
            value: 1.0,
        }];
        inst.process(&mut ProcessContext {
            frames: BLOCK as usize,
            sample_rate: SR,
            inputs: &[&steady_in, &steady_in],
            outputs: &mut [&mut out_l, &mut out_r],
            note_events: &[],
            parameter_events: &ev,
            sidechain: None,
            transport: None,
        });
        assert!(
            (out_l[0] - before).abs() < 1e-4,
            "{id} clicked when enabling clip: {before} -> {}",
            out_l[0]
        );
    }
}

#[test]
fn high_rate_hilbert_tape_dc_and_bass_sub_phase_invariance() {
    let make = |id: &str, sr: f64, pairs: &[(&str, f64)]| {
        let plugin = builtin_effect_plugins()
            .into_iter()
            .find(|p| p.descriptor().plugin_id == id)
            .unwrap();
        let h = HostContext {
            sample_rate: sr,
            max_block_size: 256,
        };
        let params: BTreeMap<String, f64> = pairs.iter().map(|(k, v)| ((*k).into(), *v)).collect();
        plugin
            .try_create_v3(&CreateContext {
                host: &h,
                resample_quality: ResampleQuality::Sinc256,
                parameters: &params,
                state: None,
                resources: &PluginResources::new(),
                callbacks: None,
            })
            .unwrap()
    };

    let sr192 = 192_000.0;
    let mut fs = make("oxitone.frequency-shifter", sr192, &[("shiftHz", 50.0)]);
    assert_eq!(fs.latency_frames(), 512);
    let n192 = 96_000usize;
    let low_tone: Vec<f32> = (0..n192)
        .map(|i| 0.4 * (std::f64::consts::TAU * 350.0 * i as f64 / sr192).sin() as f32)
        .collect();
    let mut out_l = vec![0.0f32; n192];
    let mut out_r = vec![0.0f32; n192];
    for start in (0..n192).step_by(256) {
        let end = (start + 256).min(n192);
        fs.process(&mut ProcessContext {
            frames: end - start,
            sample_rate: sr192,
            inputs: &[&low_tone[start..end], &low_tone[start..end]],
            outputs: &mut [&mut out_l[start..end], &mut out_r[start..end]],
            note_events: &[],
            parameter_events: &[],
            sidechain: None,
            transport: None,
        });
    }
    let dft = |sig: &[f32], hz: f64, sr: f64| {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (n, &v) in sig.iter().enumerate() {
            let (s, c) = (std::f64::consts::TAU * hz * n as f64 / sr).sin_cos();
            re += f64::from(v) * c;
            im += f64::from(v) * s;
        }
        2.0 * re.hypot(im) / sig.len() as f64
    };
    let desired = dft(&out_l[48_000..], 400.0, sr192);
    let image = dft(&out_l[48_000..], 300.0, sr192);
    assert!(desired > 0.38 && image < desired * 0.02);

    let mut tape = make(
        "oxitone.tape",
        SR,
        &[
            ("driveDb", 18.0),
            ("bias", 1.0),
            ("wow", 0.0),
            ("flutter", 0.0),
        ],
    );
    let mid_tone: Vec<f32> = (0..24_000)
        .map(|i| 0.5 * (std::f64::consts::TAU * 440.0 * i as f64 / SR).sin() as f32)
        .collect();
    let mut tl = vec![0.0f32; 24_000];
    let mut tr = vec![0.0f32; 24_000];
    for start in (0..24_000).step_by(256) {
        let end = (start + 256).min(24_000);
        tape.process(&mut ProcessContext {
            frames: end - start,
            sample_rate: SR,
            inputs: &[&mid_tone[start..end], &mid_tone[start..end]],
            outputs: &mut [&mut tl[start..end], &mut tr[start..end]],
            note_events: &[],
            parameter_events: &[],
            sidechain: None,
            transport: None,
        });
    }
    let dc = tl[12_000..].iter().map(|&v| f64::from(v)).sum::<f64>() / 12_000.0;
    assert!(dc.abs() < 0.005, "tape biased DC offset too high: {dc}");

    let mut bass = make(
        "oxitone.bass-enhancer",
        SR,
        &[("harmonics", 0.0), ("subAmount", 1.0), ("dryLow", 0.0)],
    );
    let bl_in: Vec<f32> = (0..24_000)
        .map(|i| 0.4 * (std::f64::consts::TAU * 80.0 * (i as f64 + 0.5) / SR).sin() as f32)
        .collect();
    let br_in: Vec<f32> = (0..24_000)
        .map(|i| 0.4 * (std::f64::consts::TAU * 80.0 * (i as f64 - 0.5) / SR).sin() as f32)
        .collect();
    let mut bl = vec![0.0f32; 24_000];
    let mut br = vec![0.0f32; 24_000];
    for start in (0..24_000).step_by(256) {
        let end = (start + 256).min(24_000);
        bass.process(&mut ProcessContext {
            frames: end - start,
            sample_rate: SR,
            inputs: &[&bl_in[start..end], &br_in[start..end]],
            outputs: &mut [&mut bl[start..end], &mut br[start..end]],
            note_events: &[],
            parameter_events: &[],
            sidechain: None,
            transport: None,
        });
    }
    let mono_sub_rms = (bl[12_000..]
        .iter()
        .zip(&br[12_000..])
        .map(|(&l, &r)| (0.5 * f64::from(l + r)).powi(2))
        .sum::<f64>()
        / 12_000.0)
        .sqrt();
    assert!(mono_sub_rms > 0.04, "mono_sub_rms={mono_sub_rms}");
}
