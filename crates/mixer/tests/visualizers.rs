#[path = "../../render/tests/common/allocations.rs"]
mod allocations;

use std::collections::BTreeMap;
use std::sync::Arc;

use oxitone_core::wire::{EffectRef, MixerChannelSpec};
use oxitone_graph::{
    ChannelLayout, HostContext, ParameterEvent, PluginKind, PluginRegistry, ProcessContext,
};
use oxitone_mixer::tap::AudioTap;
use oxitone_mixer::{
    builtin_effect_plugins, builtin_visualizer_plugins, is_visualizer_plugin, ChannelInput,
    MixerEngine, VISUALIZER_PLUGIN_IDS,
};

fn registry() -> PluginRegistry {
    let mut reg = PluginRegistry::new();
    for plugin in builtin_effect_plugins()
        .into_iter()
        .chain(builtin_visualizer_plugins())
    {
        reg.register(Arc::from(plugin)).unwrap();
    }
    reg
}

fn effect(plugin_id: &str, mix: Option<f64>, bypass: Option<bool>) -> EffectRef {
    EffectRef {
        state: None,
        instance_id: Some(format!("id_{}", plugin_id.replace('.', "_"))),
        plugin_id: plugin_id.to_string(),
        plugin_version: "1.0.0".to_string(),
        parameters: BTreeMap::new(),
        resources: None,
        bypass,
        mix,
    }
}

#[test]
fn visualizer_descriptors_expose_zero_latency_and_tail_at_v1() {
    let plugins = builtin_visualizer_plugins();
    assert_eq!(plugins.len(), VISUALIZER_PLUGIN_IDS.len());
    for id in VISUALIZER_PLUGIN_IDS {
        assert!(is_visualizer_plugin(id));
        let plugin = plugins
            .iter()
            .find(|p| p.descriptor().plugin_id == id)
            .expect("missing visualizer plugin");
        let desc = plugin.descriptor();
        assert_eq!(desc.plugin_version, "1.0.0");
        assert_eq!(desc.kind, PluginKind::Effect);
        assert_eq!(desc.input_layout, ChannelLayout::Stereo);
        assert_eq!(desc.output_layout, ChannelLayout::Stereo);
        let inst = plugin.create(&HostContext {
            sample_rate: 48_000.0,
            max_block_size: 256,
        });
        assert_eq!(inst.latency_frames(), 0);
        assert_eq!(inst.tail_frames(), 0);
    }
    assert!(!is_visualizer_plugin("oxitone.eq"));
    assert_eq!(builtin_effect_plugins().len(), 40);
}

#[test]
fn passthrough_visualizers_are_bit_exact_and_allocation_free() {
    let plugins = builtin_visualizer_plugins();
    let in_l: Vec<f32> = (0..256).map(|i| ((i as f32) * 0.13).sin() * 0.7).collect();
    let in_r: Vec<f32> = (0..256).map(|i| ((i as f32) * 0.29).cos() * 0.5).collect();
    for plugin in &plugins {
        let mut inst = plugin.create(&HostContext {
            sample_rate: 48_000.0,
            max_block_size: 256,
        });
        inst.prepare(48_000.0, 256);
        let events: Vec<_> = plugin
            .descriptor()
            .parameters
            .iter()
            .map(|p| ParameterEvent {
                frame_offset: 0,
                parameter_id: p.id.as_str(),
                value: p.max,
            })
            .collect();
        let mut out_l = vec![0.0_f32; 256];
        let mut out_r = vec![0.0_f32; 256];
        assert_eq!(
            allocations::count(|| {
                inst.process(&mut ProcessContext {
                    frames: 256,
                    sample_rate: 48_000.0,
                    inputs: &[&in_l, &in_r],
                    outputs: &mut [&mut out_l, &mut out_r],
                    note_events: &[],
                    parameter_events: &events,
                    sidechain: None,
                    transport: None,
                });
            }),
            (0, 0)
        );
        for i in 0..256 {
            assert_eq!(out_l[i].to_bits(), in_l[i].to_bits());
            assert_eq!(out_r[i].to_bits(), in_r[i].to_bits());
        }
    }

    let reg = registry();
    let plain_bus = MixerChannelSpec {
        insert_routes: None,
        id: "mix_master".into(),
        name: None,
        level: 1.0,
        balance: 0.0,
        master_send_ratio: None,
        inserts: vec![],
        sends: vec![],
        mute: None,
        solo: None,
    };
    let mut vis_bus = plain_bus.clone();
    vis_bus.inserts = VISUALIZER_PLUGIN_IDS
        .iter()
        .enumerate()
        .map(|(i, id)| effect(id, Some(0.1 * (i as f64 + 1.0)), Some(i % 2 == 0)))
        .collect();
    let mut engine_plain = MixerEngine::build(48_000.0, 256, &[plain_bus], &reg).unwrap();
    let mut engine_vis = MixerEngine::build(48_000.0, 256, &[vis_bus], &reg).unwrap();
    let mut plain_out = (vec![0.0_f32; 256], vec![0.0_f32; 256]);
    let mut vis_out = (vec![0.0_f32; 256], vec![0.0_f32; 256]);
    let input_p = [ChannelInput {
        bus_id: "mix_master",
        left: &in_l,
        right: &in_r,
    }];
    let input_v = [ChannelInput {
        bus_id: "mix_master",
        left: &in_l,
        right: &in_r,
    }];
    engine_plain.process_block(&input_p, &mut plain_out.0, &mut plain_out.1);
    assert_eq!(
        allocations::count(|| {
            engine_vis.process_block(&input_v, &mut vis_out.0, &mut vis_out.1);
        }),
        (0, 0)
    );
    for i in 0..256 {
        assert_eq!(plain_out.0[i].to_bits(), vis_out.0[i].to_bits());
        assert_eq!(plain_out.1[i].to_bits(), vis_out.1[i].to_bits());
    }
}

#[test]
fn audio_tap_handles_wraparound_bypass_and_zero_allocation_spsc() {
    let tap = Arc::new(AudioTap::new(64));
    assert_eq!(tap.capacity_frames(), 64);
    assert!(!tap.effective_bypass(false));
    assert!(tap.effective_bypass(true));
    tap.set_bypass_override(Some(true));
    assert!(tap.effective_bypass(false));
    tap.set_bypass_override(Some(false));
    assert!(!tap.effective_bypass(true));
    tap.set_bypass_override(None);
    assert!(tap.effective_bypass(true));

    let left = [0.25_f32, f32::NAN, -0.5, f32::INFINITY];
    let right = [-0.25_f32, 0.75, f32::NEG_INFINITY, 0.125];
    assert_eq!(allocations::count(|| tap.capture(&left, &right)), (0, 0));
    let mut out = [0.0_f32; 8];
    assert_eq!(tap.read_frames(&mut out), 4);
    assert_eq!(out, [0.25, -0.25, 0.0, 0.75, -0.5, 0.0, 0.0, 0.125]);
    assert!((tap.meter().0 - 0.75).abs() < 1e-6);

    let producer_tap = tap.clone();
    let producer = std::thread::spawn(move || {
        let mut sent = 0usize;
        let mut l = [0.0_f32; 32];
        let mut r = [0.0_f32; 32];
        while sent < 2048 {
            for i in 0..32 {
                l[i] = (sent + i) as f32;
                r[i] = -((sent + i) as f32);
            }
            let interleaved: Vec<f32> = l.iter().zip(&r).flat_map(|(&a, &b)| [a, b]).collect();
            let wrote = producer_tap.write_frames(&interleaved);
            sent += wrote;
            if wrote == 0 {
                std::thread::yield_now();
            }
        }
    });
    let mut received = Vec::with_capacity(2048);
    let mut chunk = [0.0_f32; 64];
    while received.len() < 2048 {
        let got = tap.read_frames(&mut chunk);
        for i in 0..got {
            received.push((chunk[2 * i], chunk[2 * i + 1]));
        }
        if got == 0 {
            std::thread::yield_now();
        }
    }
    producer.join().unwrap();
    for (idx, &(l, r)) in received.iter().enumerate() {
        assert_eq!(l, idx as f32);
        assert_eq!(r, -(idx as f32));
    }
}
