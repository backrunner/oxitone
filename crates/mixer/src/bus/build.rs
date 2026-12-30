//! Control-thread mixer construction, resource preparation and routing/PDC.
use super::{Bus, InsertSlot, MixerEngine, SendSlot};
use crate::meter::{BusMeter, TruePeakMeter};
use crate::pdc::{plan_pdc, DelayLine};
use oxitone_core::error::OxitoneError;
use oxitone_core::wire::{EntityId, MixerChannelSpec, ResampleQuality};
use oxitone_dsp::gain_pan::{LinearSmoother, OnePoleSmoother};
use oxitone_graph::abi::HostContext;
use oxitone_graph::registry::PluginRegistry;
use oxitone_graph::topology::{build_mixer_routing, MASTER_MIXER_CHANNEL_ID};
use std::collections::BTreeMap;

impl MixerEngine {
    /// Compile from validated mixer channel specs. Insert plugins are
    /// created through the registry (ABI v1), prepared, and seeded with the
    /// `EffectRef` parameter values. Control thread; allocates.
    pub fn build(
        sample_rate: f64,
        max_block_size: u32,
        channels: &[MixerChannelSpec],
        registry: &PluginRegistry,
    ) -> Result<Self, OxitoneError> {
        Self::build_with_resources(
            sample_rate,
            max_block_size,
            channels,
            registry,
            None,
            ResampleQuality::default(),
        )
    }

    pub fn build_with_resources(
        sample_rate: f64,
        max_block_size: u32,
        channels: &[MixerChannelSpec],
        registry: &PluginRegistry,
        resources: Option<&dyn crate::effects::space::convolver::ImpulseProvider>,
        resample_quality: ResampleQuality,
    ) -> Result<Self, OxitoneError> {
        let routing = build_mixer_routing(channels)?;
        let specs: BTreeMap<&str, &MixerChannelSpec> =
            channels.iter().map(|c| (c.id.as_str(), c)).collect();
        let max_block = max_block_size as usize;
        let host = HostContext {
            sample_rate,
            max_block_size,
        };

        oxitone_graph::insert_routes::validate_capabilities(channels, registry)?;
        let mut insert_latency: BTreeMap<EntityId, u64> = BTreeMap::new();
        let mut insert_chains: BTreeMap<EntityId, Vec<InsertSlot>> = BTreeMap::new();
        for id in &routing.order {
            let (slots, latency) = match specs.get(id.as_str()) {
                Some(spec) => super::insert::build::build(
                    spec,
                    channels,
                    &routing,
                    registry,
                    &host,
                    resources,
                    resample_quality,
                )?,
                None => (Vec::new(), 0),
            };
            insert_latency.insert(id.clone(), latency);
            insert_chains.insert(id.clone(), slots);
        }

        let pdc = plan_pdc(&routing, &insert_latency);
        let max_edge_delay = pdc.edge_delays.values().copied().max().unwrap_or(0) as usize;

        let mut buses = Vec::new();
        let mut index = BTreeMap::new();
        for (position, id) in routing.order.iter().enumerate() {
            let is_master = id == MASTER_MIXER_CHANNEL_ID;
            let spec = specs.get(id.as_str());
            let mut level = OnePoleSmoother::new(sample_rate, 20.0);
            level.snap(spec.map(|s| s.level as f32).unwrap_or(1.0));
            let mut balance = OnePoleSmoother::new(sample_rate, 5.0);
            balance.snap(spec.map(|s| s.balance as f32).unwrap_or(0.0));
            let mute = spec.and_then(|s| s.mute).unwrap_or(false);
            let audible_target = if mute { 0.0 } else { 1.0 };
            let mute_ramp_samples = ((sample_rate * 0.002).round() as u32).max(1);
            let sends = spec
                .map(|s| {
                    s.sends
                        .iter()
                        .filter_map(|send| {
                            let dest = routing
                                .order
                                .iter()
                                .position(|d| d == &send.destination_id)?;
                            let sidechain = send.sidechain.unwrap_or(false);
                            let mut delay = DelayLine::new(max_edge_delay, max_block);
                            delay.set_delay(
                                pdc.edge_delays
                                    .get(&(id.clone(), send.destination_id.clone(), sidechain))
                                    .copied()
                                    .unwrap_or(0) as usize,
                            );
                            Some(SendSlot {
                                dest_index: dest,
                                sidechain,
                                pre_fader: send.pre_fader.unwrap_or(false),
                                ratio: send.ratio as f32,
                                delay,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut master_delay = DelayLine::new(max_edge_delay, max_block);
            master_delay.set_delay(
                pdc.edge_delays
                    .get(&(id.clone(), MASTER_MIXER_CHANNEL_ID.to_string(), false))
                    .copied()
                    .unwrap_or(0) as usize,
            );
            index.insert(id.clone(), position);
            buses.push(Bus {
                id: id.clone(),
                is_master,
                inserts: insert_chains.remove(id).unwrap_or_default(),
                level,
                balance,
                audible_gain: LinearSmoother::new(audible_target),
                audible_target,
                mute_ramp_samples,
                first_audio: true,
                mute,
                solo: spec.and_then(|s| s.solo).unwrap_or(false),
                master_send_ratio: spec.and_then(|s| s.master_send_ratio).unwrap_or(1.0) as f32,
                sends,
                input_sends: Vec::new(),
                input_delay: super::SumDelay::new(pdc.bus_input_latency[id] as usize),
                input: super::StereoSum::new(max_block),
                detector: super::StereoSum::new(max_block),
                master_delay,
                sum_l: vec![0.0; max_block],
                sum_r: vec![0.0; max_block],
                work_l: vec![0.0; max_block],
                work_r: vec![0.0; max_block],
                out_l: vec![0.0; max_block],
                out_r: vec![0.0; max_block],
                meter: BusMeter::new(),
            });
        }

        let mut engine = Self {
            sample_rate,
            max_block,
            buses,
            dag_levels: Vec::new(),
            index,
            respect_solo: false,
            pdc,
            true_peak: TruePeakMeter::new(max_block),
            stem_taps: None,
            stem_block: None,
        };
        super::route::build::prepare(&mut engine, channels);
        engine.dag_levels = compute_dag_levels(&engine.buses);
        Ok(engine)
    }
}

/// Partition buses into topological DAG layers based on all inter-bus send,
/// sidechain, auxiliary input, and auxiliary output edges. Preserves ascending
/// bus index order inside each layer; Master always sits alone in the final layer.
fn compute_dag_levels(buses: &[Bus]) -> Vec<Vec<usize>> {
    let count = buses.len();
    if count == 0 {
        return Vec::new();
    }
    let master = count - 1;
    let mut depth = vec![0usize; count];
    for (i, bus) in buses.iter().enumerate() {
        let next = depth[i] + 1;
        for send in &bus.sends {
            if send.dest_index < master {
                depth[send.dest_index] = depth[send.dest_index].max(next);
            }
        }
        for send in &bus.input_sends {
            if send.dest_index < master {
                depth[send.dest_index] = depth[send.dest_index].max(next);
            }
        }
        for slot in &bus.inserts {
            for route in &slot.outputs {
                if route.dest_index < master {
                    depth[route.dest_index] = depth[route.dest_index].max(next);
                }
            }
        }
    }
    let max_non_master = depth[..master].iter().copied().max().unwrap_or(0);
    let total_levels = if master == 0 { 1 } else { max_non_master + 2 };
    let mut levels = vec![Vec::new(); total_levels];
    for (i, &d) in depth[..master].iter().enumerate() {
        levels[d].push(i);
    }
    levels[total_levels - 1].push(master);
    levels.retain(|l| !l.is_empty());
    levels
}
