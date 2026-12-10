//! Descriptor validation, smoke, determinism and behavior tests for the 12
//! Phase 1 built-in effect plugins.

use oxitone_graph::abi::{HostContext, ParameterEvent, PluginInstance, ProcessContext};
use oxitone_mixer::builtin_effect_plugins;

const SR: f64 = 48_000.0;
const BLOCK: u32 = 128;

const EXPECTED: [(&str, u64); 40] = [
    ("oxitone.eq", 0),
    ("oxitone.clipper", 72),
    ("oxitone.filter", 0),
    ("oxitone.phaser", 48),
    ("oxitone.reverb", 0),
    ("oxitone.compressor", 0),
    ("oxitone.delay", 0),
    ("oxitone.gate", 0),
    ("oxitone.chorus", 0),
    ("oxitone.saturator", 72),
    ("oxitone.utility", 0),
    ("oxitone.distortion", 72),
    ("oxitone.multiband", 0),
    ("oxitone.nonlinear-filter", 48),
    ("oxitone.compactor", 0),
    ("oxitone.multiband-dynamics", 0),
    ("oxitone.resonator", 0),
    ("oxitone.frequency-shifter", 128),
    ("oxitone.pitch-shifter", 1208),
    ("oxitone.flanger", 0),
    ("oxitone.convolver", 256),
    ("oxitone.bitcrush", 0),
    ("oxitone.tape", 288),
    ("oxitone.spreader", 0),
    ("oxitone.limiter", 312),
    ("oxitone.transient-shaper", 0),
    ("oxitone.maximizer", 312),
    ("oxitone.balance", 0),
    ("oxitone.de-esser", 0),
    ("oxitone.auto-pan", 0),
    ("oxitone.exciter", 72),
    ("oxitone.stereo-imager", 0),
    ("oxitone.dynamic-eq", 0),
    ("oxitone.multiband-transient", 0),
    ("oxitone.spectral-balancer", 0),
    ("oxitone.bus-compressor", 0),
    ("oxitone.warmth", 48),
    ("oxitone.bass-enhancer", 48),
    ("oxitone.bass-contour", 0),
    ("oxitone.isolator", 0),
];

fn host() -> HostContext {
    HostContext {
        sample_rate: SR,
        max_block_size: BLOCK,
    }
}

/// Render `blocks` blocks of a 1 kHz sine (amplitude 0.5) through the
/// instance; returns the concatenated left output.
fn render(
    instance: &mut dyn PluginInstance,
    parameters: &[(&str, f64)],
    blocks: usize,
    sidechain_amp: Option<f32>,
) -> Vec<f32> {
    let frames = BLOCK as usize;
    let in_l: Vec<f32> = (0..frames)
        .map(|i| 0.5 * (i as f32 * 1000.0 * 2.0 * core::f32::consts::PI / SR as f32).sin())
        .collect();
    let in_r = in_l.clone();
    let sc_l: Vec<f32> = vec![sidechain_amp.unwrap_or(0.0); frames];
    let sc_r = sc_l.clone();
    let events: Vec<ParameterEvent<'_>> = parameters
        .iter()
        .map(|(id, value)| ParameterEvent {
            frame_offset: 0,
            parameter_id: id,
            value: *value,
        })
        .collect();
    let mut rendered = Vec::new();
    for block in 0..blocks {
        let mut out_l = vec![0.0f32; frames];
        let mut out_r = vec![0.0f32; frames];
        {
            let inputs: [&[f32]; 2] = [&in_l, &in_r];
            let sc: [&[f32]; 2] = [&sc_l, &sc_r];
            let mut outputs: [&mut [f32]; 2] = [&mut out_l, &mut out_r];
            let mut ctx = ProcessContext {
                frames,
                sample_rate: SR,
                inputs: &inputs,
                outputs: &mut outputs,
                note_events: &[],
                parameter_events: if block == 0 { &events } else { &[] },
                sidechain: sidechain_amp.map(|_| &sc[..]),
                transport: None,
            };
            instance.process(&mut ctx);
        }
        rendered.extend_from_slice(&out_l);
    }
    rendered
}

#[test]
fn descriptors_are_valid_and_complete() {
    let plugins = builtin_effect_plugins();
    assert_eq!(plugins.len(), EXPECTED.len());
    let mut ids: Vec<&str> = plugins
        .iter()
        .map(|p| p.descriptor().plugin_id.as_str())
        .collect();
    ids.sort_unstable();
    let mut expected: Vec<&str> = EXPECTED.iter().map(|(id, _)| *id).collect();
    expected.sort_unstable();
    assert_eq!(ids, expected);
    for plugin in &plugins {
        let descriptor = plugin.descriptor();
        assert_eq!(descriptor.plugin_version, "1.0.0");
        descriptor
            .validate()
            .unwrap_or_else(|e| panic!("{}: {e}", descriptor.plugin_id));
        assert!(
            !descriptor.parameters.is_empty(),
            "{}",
            descriptor.plugin_id
        );
        for spec in &descriptor.parameters {
            assert_eq!(
                spec.automation,
                Some(true),
                "{}.{}",
                descriptor.plugin_id,
                spec.id
            );
        }
        // Static across calls.
        assert!(std::ptr::eq(plugin.descriptor(), descriptor));
    }
    // Capability contracts.
    for sc_id in [
        "oxitone.compressor",
        "oxitone.limiter",
        "oxitone.dynamic-eq",
        "oxitone.bus-compressor",
    ] {
        let plugin = plugins
            .iter()
            .find(|p| p.descriptor().plugin_id == sc_id)
            .unwrap();
        assert!(plugin.descriptor().capabilities.sidechain_input, "{sc_id}");
    }
    for tail_id in ["oxitone.reverb", "oxitone.delay", "oxitone.chorus"] {
        let plugin = plugins
            .iter()
            .find(|p| p.descriptor().plugin_id == tail_id)
            .unwrap();
        assert!(plugin.descriptor().capabilities.reports_tail, "{tail_id}");
    }
}

#[test]
fn every_effect_smoke_and_deterministic() {
    for plugin in builtin_effect_plugins() {
        let id = plugin.descriptor().plugin_id.as_str();
        let mut instance = plugin.create(&host());
        instance.prepare(SR, BLOCK);
        assert_eq!(
            instance.latency_frames(),
            { EXPECTED.iter().find(|(eid, _)| *eid == id).unwrap().1 },
            "{id} latency"
        );
        // Delay outputs 100% wet at a default 0.25 s time; shorten it so
        // the echo lands inside the render window.
        let params: &[(&str, f64)] = if id == "oxitone.delay" {
            &[("timeSeconds", 0.002)]
        } else {
            &[]
        };
        // Apply parameters, then snap smoothers via reset (control thread).
        render(&mut *instance, params, 1, None);
        instance.reset();
        let first = render(&mut *instance, &[], 32, None);
        assert!(first.iter().all(|x| x.is_finite()), "{id} finite");
        let energy: f64 = first.iter().map(|&x| (x as f64).powi(2)).sum();
        assert!(energy > 1e-6, "{id} non-silent (energy {energy})");
        // Byte-identical second run after reset.
        instance.reset();
        let second = render(&mut *instance, &[], 32, None);
        assert_eq!(first.len(), second.len());
        for (i, (a, b)) in first.iter().zip(second.iter()).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "{id} determinism at {i}");
        }
    }
}
