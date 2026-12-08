use std::collections::BTreeMap;
use std::sync::Arc;

use oxitone_core::wire::{EffectRef, MixerChannelSpec, SendSpec};
use oxitone_graph::registry::PluginRegistry;
use oxitone_mixer::{builtin_effect_plugins, ChannelInput, MixerEngine};

pub(crate) const SR: f64 = 48_000.0;
pub(crate) const BLOCK: usize = 128;

pub(crate) fn registry() -> PluginRegistry {
    let mut registry = PluginRegistry::new();
    for plugin in builtin_effect_plugins() {
        registry.register(Arc::from(plugin)).unwrap();
    }
    registry
}

pub(crate) fn effect(plugin_id: &str, parameters: &[(&str, f64)]) -> EffectRef {
    EffectRef {
        state: None,
        instance_id: None,
        plugin_id: plugin_id.to_string(),
        plugin_version: "1.0.0".to_string(),
        parameters: parameters
            .iter()
            .map(|(id, v)| (id.to_string(), *v))
            .collect::<BTreeMap<_, _>>(),
        resources: None,
        bypass: None,
        mix: None,
    }
}

pub(crate) struct BusSpec {
    pub id: &'static str,
    pub level: Option<f64>,
    pub sends: Vec<SendSpec>,
    pub inserts: Vec<EffectRef>,
    pub master_send_ratio: Option<f64>,
    pub mute: Option<bool>,
    pub solo: Option<bool>,
}

pub(crate) fn bus(spec: BusSpec) -> MixerChannelSpec {
    MixerChannelSpec {
        insert_routes: None,
        id: spec.id.to_string(),
        name: None,
        level: spec.level.unwrap_or(1.0),
        balance: 0.0,
        master_send_ratio: spec.master_send_ratio,
        inserts: spec.inserts,
        sends: spec.sends,
        mute: spec.mute,
        solo: spec.solo,
    }
}

pub(crate) fn plain(id: &'static str) -> MixerChannelSpec {
    bus(BusSpec {
        id,
        level: None,
        sends: vec![],
        inserts: vec![],
        master_send_ratio: Some(1.0),
        mute: None,
        solo: None,
    })
}

pub(crate) fn send(destination: &str, ratio: f64, pre_fader: bool, sidechain: bool) -> SendSpec {
    SendSpec {
        destination_id: destination.to_string(),
        ratio,
        pre_fader: Some(pre_fader),
        sidechain: Some(sidechain),
    }
}

fn sine_block(amp: f32, offset: usize) -> (Vec<f32>, Vec<f32>) {
    let left: Vec<f32> = (0..BLOCK)
        .map(|i| {
            amp * ((offset + i) as f32 * 1000.0 * 2.0 * core::f32::consts::PI / SR as f32).sin()
        })
        .collect();
    (left.clone(), left)
}

/// Render `blocks` blocks; `inputs_for` produces the channel inputs of each
/// block. Returns the concatenated master left output.
pub(crate) fn render(
    engine: &mut MixerEngine,
    blocks: usize,
    inputs_for: &dyn Fn(usize) -> Vec<(&'static str, f32)>,
) -> Vec<f32> {
    let mut rendered = Vec::new();
    for block in 0..blocks {
        let mut out_l = vec![0.0f32; BLOCK];
        let mut out_r = vec![0.0f32; BLOCK];
        let owned: Vec<(Vec<f32>, Vec<f32>, &'static str)> = inputs_for(block)
            .into_iter()
            .map(|(id, amp)| {
                let (l, r) = sine_block(amp, block * BLOCK);
                (l, r, id)
            })
            .collect();
        let inputs: Vec<ChannelInput<'_>> = owned
            .iter()
            .map(|(l, r, id)| ChannelInput {
                bus_id: id,
                left: l,
                right: r,
            })
            .collect();
        engine.process_block(&inputs, &mut out_l, &mut out_r);
        rendered.extend_from_slice(&out_l);
    }
    rendered
}

pub(crate) fn rms(buf: &[f32]) -> f64 {
    (buf.iter().map(|&x| (x as f64).powi(2)).sum::<f64>() / buf.len().max(1) as f64).sqrt()
}
