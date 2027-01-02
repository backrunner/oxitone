//! Channel runtime node: instrument instance, insert chain with built-in
//! `mix`/`bypass` (02-domain-spec.md §Mixer: 每个 insert 节点暴露内建
//! mix/bypass), fader/pan, PDC compensation
//! delay, and per-block event staging. All buffers are preallocated; the
//! per-block path performs no heap allocation (parameter events use
//! preallocated descriptor-sized storage for insert events).

use std::sync::Arc;

use oxitone_core::{wire::ParameterSpec, OxitoneError};
use oxitone_dsp::gain_pan::{mix_dry_wet, stereo_balance_gains, OnePoleSmoother};
use oxitone_graph::abi::{NoteEvent, PluginInstance, ProcessContext, TransportInfo};
use oxitone_graph::execution::{Execution, ProcessPosition};
use oxitone_mixer::DelayLine;
#[path = "insert_links.rs"]
pub(crate) mod links;

pub use crate::insert::{BeatParam, InsertNode};

/// One arrangement channel with its instrument and insert chain.
pub struct ChannelNode {
    pub id: String,
    pub bus_id: String,
    pub bus_index: usize,
    pub(crate) output_routes: Vec<crate::output_route::OutputRoute>,
    pub instrument: Box<dyn PluginInstance>,
    pub instrument_param_ids: Arc<Vec<String>>,
    /// Descriptor parameter specs aligned with `instrument_param_ids`
    /// (host `setParameter` validation and range checks).
    pub instrument_specs: Arc<Vec<ParameterSpec>>,
    /// Initial parameter events for plugins that defer setup to block 0.
    pub instrument_initial: Vec<(usize, f64)>,
    pub transport: Option<TransportInfo>,
    pub inserts: Vec<InsertNode>,
    pub(crate) links: Vec<links::Binding>,
    pub level: OnePoleSmoother,
    pub pan: OnePoleSmoother,
    pub mute: bool,
    pub solo: bool,
    /// Effective swing for dispatch (static or automated control value).
    pub swing: f64,
    /// Optional intra-channel clip alignment delay when `instrument.latency_frames() > 0`.
    pub clip_delay: Option<(DelayLine, Vec<f32>, Vec<f32>)>,
    /// PDC compensation: delays this channel so every channel path has the
    /// same total latency (uniform alignment to the longest channel chain).
    pub comp: DelayLine,
    pub dry_l: Vec<f32>,
    pub dry_r: Vec<f32>,
    pub wet_l: Vec<f32>,
    pub wet_r: Vec<f32>,
    pub out_l: Vec<f32>,
    pub out_r: Vec<f32>,
    pub delayed_l: Vec<f32>,
    pub delayed_r: Vec<f32>,
    /// Staged note events for the current block (sorted by frame offset).
    pub notes: Vec<NoteEvent>,
    /// One preallocated event per declared instrument parameter per segment.
    pub instrument_staged: oxitone_mixer::parameter_queue::ParameterQueue,
    pub first_block: bool,
    /// Note-on shift per pitch for swing dispatch (frames; note-offs reuse
    /// the shift of their note-on so durations survive swing).
    pub note_shift: [i64; 128],
    pub note_active: [bool; 128],
    /// Nothing can play this channel, so its instrument and inserts are not processed and its
    /// outputs stay silent. The first note wakes it for the lifetime of the graph.
    pub(crate) dormant: bool,
}

impl ChannelNode {
    /// Stage initial instrument values and insert control-rate events.
    pub fn stage_initial(&mut self) {
        if self.first_block {
            for &(index, value) in &self.instrument_initial {
                self.instrument_staged.set(index, value);
            }
            self.first_block = false;
        }
        for insert in &mut self.inserts {
            insert.stage_initial();
        }
    }

    /// The channel when it has to run this segment. A note ends its rest. RT-safe.
    pub(crate) fn awake(&mut self) -> Option<&mut Self> {
        self.dormant &= self.notes.is_empty();
        (!self.dormant).then_some(self)
    }

    /// Phase 1: run the instrument into `dry_l`/`dry_r` (overwrite).
    /// Sample-clip contributions are added onto these buffers by the
    /// renderer before [`ChannelNode::process_chain`]. RT-safe.
    pub fn process_instrument<E: Execution>(
        &mut self,
        frames: usize,
        sample_rate: f64,
        position: &ProcessPosition,
    ) -> Result<(), OxitoneError> {
        self.instrument_staged.with_events(|events| {
            for binding in &mut self.links {
                binding.stage(&mut self.inserts, events);
            }
            let mut outputs: [&mut [f32]; 2] =
                [&mut self.dry_l[..frames], &mut self.dry_r[..frames]];
            let mut ctx = ProcessContext {
                frames,
                sample_rate,
                inputs: &[],
                outputs: &mut outputs,
                note_events: &self.notes,
                parameter_events: events,
                sidechain: None,
                transport: self.transport,
            };
            E::process(self.instrument.as_mut(), &mut ctx, position)
        })?;
        self.notes.clear();
        for route in &mut self.output_routes {
            let output = self.instrument.output_bus(route.bus_index).ok_or_else(|| {
                OxitoneError::new(
                    "RealtimeFault",
                    "instrument auxiliary output is unavailable",
                )
            })?;
            if output.iter().any(|channel| channel.len() < frames) {
                return Err(OxitoneError::new(
                    "RealtimeFault",
                    "instrument auxiliary output is shorter than the process block",
                ));
            }
            route.left[..frames].copy_from_slice(&output[0][..frames]);
            route.right[..frames].copy_from_slice(&output[1][..frames]);
        }
        Ok(())
    }

    /// Phase 2: inserts (mix/bypass) → fader/pan/mute into
    /// `out_l`/`out_r`, then the compensation delay into
    /// `delayed_l`/`delayed_r`. RT-safe.
    pub fn process_chain<E: Execution>(
        &mut self,
        frames: usize,
        sample_rate: f64,
        audible: bool,
        position: &ProcessPosition,
    ) -> Result<(), OxitoneError> {
        for insert in &mut self.inserts {
            if insert.passthrough {
                insert.staged.with_events(|_| Ok::<(), OxitoneError>(()))?;
                if let Some(tap) = &insert.tap {
                    if !tap.effective_bypass(insert.bypass) {
                        tap.capture(&self.dry_l[..frames], &self.dry_r[..frames]);
                    }
                }
                continue;
            }
            insert.staged.with_events(|events| {
                let inputs: [&[f32]; 2] = [&self.dry_l[..frames], &self.dry_r[..frames]];
                let mut outputs: [&mut [f32]; 2] =
                    [&mut self.wet_l[..frames], &mut self.wet_r[..frames]];
                let mut ctx = ProcessContext {
                    frames,
                    sample_rate,
                    inputs: &inputs,
                    outputs: &mut outputs,
                    note_events: &[],
                    parameter_events: events,
                    sidechain: None,
                    transport: insert.transport,
                };
                E::process(insert.instance.as_mut(), &mut ctx, position)
            })?;
            let target_bypass = if insert.bypass { 0.0 } else { 1.0 };
            if insert.first_audio {
                insert.bypass_gain.set_target(target_bypass, 0);
                insert.bypass_target = target_bypass;
                insert.first_audio = false;
            } else if (target_bypass - insert.bypass_target).abs() > 0.5 {
                insert
                    .bypass_gain
                    .set_target(target_bypass, insert.bypass_ramp_samples);
                insert.bypass_target = target_bypass;
            }
            if !insert.bypass
                && insert.bypass_gain.is_settled()
                && insert.mix.is_settled()
                && insert.mix.value_f64() >= 1.0
                && insert.dry_delay.delay_frames() == 0
            {
                std::mem::swap(&mut self.dry_l, &mut self.wet_l);
                std::mem::swap(&mut self.dry_r, &mut self.wet_r);
                continue;
            }
            insert.delayed_l[..frames].fill(0.0);
            insert.delayed_r[..frames].fill(0.0);
            insert.dry_delay.process_add(
                &self.dry_l[..frames],
                &self.dry_r[..frames],
                1.0,
                &mut insert.delayed_l[..frames],
                &mut insert.delayed_r[..frames],
            );
            // Preserve the plugin latency in both dry and bypass paths.
            if insert.mix.is_settled() && insert.bypass_gain.is_settled() {
                let mix = insert.mix.value_f64() * f64::from(insert.bypass_gain.value());
                if mix <= 0.0 {
                    self.dry_l[..frames].copy_from_slice(&insert.delayed_l[..frames]);
                    self.dry_r[..frames].copy_from_slice(&insert.delayed_r[..frames]);
                } else if mix >= 1.0 {
                    std::mem::swap(&mut self.dry_l, &mut self.wet_l);
                    std::mem::swap(&mut self.dry_r, &mut self.wet_r);
                } else {
                    for n in 0..frames {
                        self.dry_l[n] = mix_dry_wet(insert.delayed_l[n], self.wet_l[n], mix);
                        self.dry_r[n] = mix_dry_wet(insert.delayed_r[n], self.wet_r[n], mix);
                    }
                }
            } else {
                for n in 0..frames {
                    let mix = insert.mix.next_f64() * insert.bypass_gain.next_f64();
                    if mix <= 0.0 {
                        self.dry_l[n] = insert.delayed_l[n];
                        self.dry_r[n] = insert.delayed_r[n];
                    } else {
                        self.dry_l[n] = mix_dry_wet(insert.delayed_l[n], self.wet_l[n], mix);
                        self.dry_r[n] = mix_dry_wet(insert.delayed_r[n], self.wet_r[n], mix);
                    }
                }
            }
        }

        // Fader: smoothed level, smoothed unity-center stereo balance, sample-accurate mute/solo gate.
        if self.level.is_settled() && self.pan.is_settled() {
            let (gl, gr) = stereo_balance_gains(self.pan.value());
            let gain = if audible { self.level.value() } else { 0.0 };
            let gain_l = gain * gl;
            let gain_r = gain * gr;
            if gain_l == 0.0 && gain_r == 0.0 {
                self.out_l[..frames].fill(0.0);
                self.out_r[..frames].fill(0.0);
                for route in &mut self.output_routes {
                    route.left[..frames].fill(0.0);
                    route.right[..frames].fill(0.0);
                }
            } else {
                for n in 0..frames {
                    self.out_l[n] = self.dry_l[n] * gain_l;
                    self.out_r[n] = self.dry_r[n] * gain_r;
                }
                for route in &mut self.output_routes {
                    for n in 0..frames {
                        route.left[n] *= gain_l;
                        route.right[n] *= gain_r;
                    }
                }
            }
        } else {
            for n in 0..frames {
                let level = self.level.next_sample();
                let (gain_l, gain_r) = stereo_balance_gains(self.pan.next_sample());
                let gain = if audible { level } else { 0.0 };
                let gl = gain * gain_l;
                let gr = gain * gain_r;
                self.out_l[n] = self.dry_l[n] * gl;
                self.out_r[n] = self.dry_r[n] * gr;
                for route in &mut self.output_routes {
                    route.left[n] *= gl;
                    route.right[n] *= gr;
                }
            }
        }

        if self.comp.delay_frames() == 0 {
            self.delayed_l[..frames].copy_from_slice(&self.out_l[..frames]);
            self.delayed_r[..frames].copy_from_slice(&self.out_r[..frames]);
        } else {
            self.delayed_l[..frames].fill(0.0);
            self.delayed_r[..frames].fill(0.0);
            self.comp.process_add(
                &self.out_l[..frames],
                &self.out_r[..frames],
                1.0,
                &mut self.delayed_l[..frames],
                &mut self.delayed_r[..frames],
            );
        }
        for route in &mut self.output_routes {
            route.process_delay(frames);
        }
        Ok(())
    }
}
