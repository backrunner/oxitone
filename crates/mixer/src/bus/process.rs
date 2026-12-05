//! Per-block render path of the mixer engine. Everything here is RT-safe:
//! no allocation, no locks, no logging; all buffers were preallocated by
//! `MixerEngine::build`.

use oxitone_core::OxitoneError;
use oxitone_dsp::gain_pan::equal_power_gains;
use oxitone_graph::execution::{Execution, ProcessPosition, Realtime};

use super::{Bus, ChannelInput, IndexedChannelInput, MixerEngine};
use crate::parallel::{DisjointBuses, ParallelRunner, SequentialRunner};

impl MixerEngine {
    /// Render one block. `inputs` are summed into their buses first (in
    /// slice order), then buses run in topological order. RT-safe: no
    /// allocation, no locks. Output is the Master fader output.
    pub fn process_block(
        &mut self,
        inputs: &[ChannelInput<'_>],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) {
        self.process_block_with(
            inputs.iter().map(|input| ChannelInput {
                bus_id: input.bus_id,
                left: input.left,
                right: input.right,
            }),
            out_left,
            out_right,
        );
    }

    /// Iterator form of [`MixerEngine::process_block`] (additive entry
    /// point for hosts that assemble inputs without a slice; identical
    /// semantics and summation order — inputs are consumed in iteration
    /// order, which the caller fixes as part of the deterministic order).
    pub fn process_block_with<'a>(
        &mut self,
        inputs: impl IntoIterator<Item = ChannelInput<'a>>,
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) {
        let _ =
            self.process_with::<Realtime>(inputs, out_left, out_right, &ProcessPosition::default());
    }

    pub fn requires_isolation(&self) -> bool {
        self.buses.iter().any(|bus| {
            bus.inserts
                .iter()
                .any(|slot| slot.instance.requires_isolation())
        })
    }

    /// True when at least one topological level contains enough independent
    /// buses to benefit from parallel execution.
    pub fn has_parallel_level(&self) -> bool {
        self.dag_levels
            .iter()
            .any(|level| should_parallelize_level(&self.buses, level))
    }

    pub fn process_with<'a, E: Execution>(
        &mut self,
        inputs: impl IntoIterator<Item = ChannelInput<'a>>,
        out_left: &mut [f32],
        out_right: &mut [f32],
        position: &ProcessPosition,
    ) -> Result<(), OxitoneError> {
        let frames = out_left.len().min(self.max_block);
        self.clear_bus_inputs(frames);
        for input in inputs {
            if let Some(&index) = self.index.get(input.bus_id) {
                self.accumulate_bus_input(index, input.left, input.right, frames);
            }
        }
        self.finish_process::<E>(frames, out_left, out_right, position, &SequentialRunner)
    }

    /// Pre-resolved bus-index variant of [`MixerEngine::process_with`]; avoids
    /// per-channel map lookups on the audio thread.
    pub fn process_indexed_with<'a, E: Execution>(
        &mut self,
        inputs: impl IntoIterator<Item = IndexedChannelInput<'a>>,
        out_left: &mut [f32],
        out_right: &mut [f32],
        position: &ProcessPosition,
    ) -> Result<(), OxitoneError> {
        self.process_indexed_parallel_with::<E>(
            inputs,
            out_left,
            out_right,
            position,
            &SequentialRunner,
        )
    }

    /// Parallel DAG-level variant: independent buses within the same topological
    /// level execute inserts, faders, and meters in parallel via `runner`, then
    /// deliver sends and master sums sequentially in fixed bus-index order so
    /// floating-point summation remains bitwise deterministic.
    pub fn process_indexed_parallel_with<'a, E: Execution>(
        &mut self,
        inputs: impl IntoIterator<Item = IndexedChannelInput<'a>>,
        out_left: &mut [f32],
        out_right: &mut [f32],
        position: &ProcessPosition,
        runner: &dyn ParallelRunner,
    ) -> Result<(), OxitoneError> {
        let frames = out_left.len().min(self.max_block);
        self.clear_bus_inputs(frames);
        for input in inputs {
            if input.bus_index < self.buses.len() {
                self.accumulate_bus_input(input.bus_index, input.left, input.right, frames);
            }
        }
        self.finish_process::<E>(frames, out_left, out_right, position, runner)
    }

    fn clear_bus_inputs(&mut self, frames: usize) {
        for bus in &mut self.buses {
            bus.sum_l[..frames].fill(0.0);
            bus.sum_r[..frames].fill(0.0);
            bus.sc_l[..frames].fill(0.0);
            bus.sc_r[..frames].fill(0.0);
            if bus.input_delay.delay_frames() != 0 {
                bus.work_l[..frames].fill(0.0);
                bus.work_r[..frames].fill(0.0);
            }
            for slot in &mut bus.inserts {
                for input in &mut slot.inputs {
                    input.incoming[0][..frames].fill(0.);
                    input.incoming[1][..frames].fill(0.);
                }
            }
        }
    }

    #[inline]
    fn accumulate_bus_input(
        &mut self,
        index: usize,
        in_left: &[f32],
        in_right: &[f32],
        frames: usize,
    ) {
        let bus = &mut self.buses[index];
        let (left, right) = if bus.input_delay.delay_frames() == 0 {
            (&mut bus.sum_l, &mut bus.sum_r)
        } else {
            (&mut bus.work_l, &mut bus.work_r)
        };
        for n in 0..frames {
            left[n] += in_left[n];
            right[n] += in_right[n];
        }
    }

    fn finish_process<E: Execution>(
        &mut self,
        frames: usize,
        out_left: &mut [f32],
        out_right: &mut [f32],
        position: &ProcessPosition,
        runner: &dyn ParallelRunner,
    ) -> Result<(), OxitoneError> {
        for bus in &mut self.buses {
            if bus.input_delay.delay_frames() == 0 {
                continue;
            }
            bus.input_delay.process_add(
                &bus.work_l[..frames],
                &bus.work_r[..frames],
                1.,
                &mut bus.sum_l[..frames],
                &mut bus.sum_r[..frames],
            );
        }
        let any_solo = self.respect_solo && self.buses.iter().any(|b| b.solo && !b.is_master);
        let sample_rate = self.sample_rate;
        for level in &self.dag_levels {
            if should_parallelize_level(&self.buses, level) {
                let disjoint = DisjointBuses::new(&mut self.buses);
                runner.for_each(level.len(), &|slot| {
                    let bus_idx = level[slot];
                    // SAFETY: `level` holds unique bus indices with no inter-bus
                    // dependencies between them; each `slot` runs at most once.
                    let bus = unsafe { disjoint.get_mut(bus_idx) };
                    process_bus_local::<E>(bus, frames, any_solo, sample_rate, position)
                })?;
                for &i in level {
                    let tap = self.stem_taps.as_mut().map(|taps| &mut taps[i]);
                    deliver_bus_outputs(&mut self.buses, i, frames, tap);
                }
            } else {
                for &i in level {
                    process_bus_local::<E>(
                        &mut self.buses[i],
                        frames,
                        any_solo,
                        sample_rate,
                        position,
                    )?;
                    let tap = self.stem_taps.as_mut().map(|taps| &mut taps[i]);
                    deliver_bus_outputs(&mut self.buses, i, frames, tap);
                }
            }
        }
        let master = &self.buses[self.buses.len() - 1];
        self.true_peak
            .add_block(&master.out_l[..frames], &master.out_r[..frames]);
        out_left[..frames].copy_from_slice(&master.out_l[..frames]);
        out_right[..frames].copy_from_slice(&master.out_r[..frames]);
        Ok(())
    }
}

fn should_parallelize_level(buses: &[Bus], level: &[usize]) -> bool {
    if level.len() < 2 {
        return false;
    }
    let with_inserts = level
        .iter()
        .filter(|&&i| !buses[i].inserts.is_empty())
        .count();
    with_inserts >= 2 || level.len() >= 8
}

/// Bus-local DSP stage (inserts, fader/balance, and meter). Independent across
/// all buses in the same DAG level; preserves `sum_l`/`sum_r` for pre-fader
/// sends delivered in [`deliver_bus_outputs`]. RT-safe.
fn process_bus_local<E: Execution>(
    bus: &mut Bus,
    frames: usize,
    any_solo: bool,
    sample_rate: f64,
    position: &ProcessPosition,
) -> Result<(), OxitoneError> {
    super::insert_process::process::<E>(bus, frames, sample_rate, position)?;

    // Fader: level (smoothed), equal-power balance, mute/solo.
    let audible = !(bus.mute || (any_solo && !bus.solo && !bus.is_master));
    let (gain_l, gain_r) = equal_power_gains(bus.balance);
    let has_auxiliary = bus.inserts.iter().any(|slot| !slot.outputs.is_empty());
    if bus.level.is_settled() && !has_auxiliary {
        let gain = if audible { bus.level.value() } else { 0.0 };
        let gl = gain * gain_l;
        let gr = gain * gain_r;
        if gl == 0.0 && gr == 0.0 {
            bus.out_l[..frames].fill(0.0);
            bus.out_r[..frames].fill(0.0);
        } else {
            for n in 0..frames {
                bus.out_l[n] = bus.sum_l[n] * gl;
                bus.out_r[n] = bus.sum_r[n] * gr;
            }
        }
    } else {
        for n in 0..frames {
            let level = bus.level.next_sample();
            let gain = if audible { level } else { 0.0 };
            let gl = gain * gain_l;
            let gr = gain * gain_r;
            bus.out_l[n] = bus.sum_l[n] * gl;
            bus.out_r[n] = bus.sum_r[n] * gr;
            if has_auxiliary {
                for slot in &mut bus.inserts {
                    for route in &mut slot.outputs {
                        route.aligned[0][n] *= gl;
                        route.aligned[1][n] *= gr;
                    }
                }
            }
        }
    }

    bus.meter
        .add_block(&bus.out_l[..frames], &bus.out_r[..frames]);
    Ok(())
}

/// Deterministic sequential send/route/Master summation for `buses[i]`.
/// `buses[i]`'s destinations all come after `i` (topological order), so
/// `split_at_mut` hands both over safely. RT-safe.
fn deliver_bus_outputs(
    buses: &mut [Bus],
    i: usize,
    frames: usize,
    mut stem_tap: Option<&mut [Vec<f32>; 2]>,
) {
    // Pre-fader send taps (post-insert signal in `sum_l`/`sum_r`).
    deliver_sends(buses, i, frames, true);
    // Post-fader sends and the masterSendRatio route to Master.
    deliver_sends(buses, i, frames, false);
    if let Some(tap) = stem_tap.as_deref_mut() {
        tap[0][..frames].fill(0.);
        tap[1][..frames].fill(0.);
    }
    super::route_process::deliver(buses, i, frames, stem_tap.as_deref_mut());
    if !buses[i].is_master {
        let master = buses.len() - 1;
        let (head, tail) = buses.split_at_mut(master);
        let bus = &mut head[i];
        let ratio = bus.master_send_ratio;
        match stem_tap {
            Some(tap) => {
                let [tap_l, tap_r] = tap;
                bus.master_delay.process_add(
                    &bus.out_l[..frames],
                    &bus.out_r[..frames],
                    ratio,
                    &mut tap_l[..frames],
                    &mut tap_r[..frames],
                );
                for n in 0..frames {
                    tail[0].sum_l[n] += tap_l[n];
                    tail[0].sum_r[n] += tap_r[n];
                }
            }
            None => {
                bus.master_delay.process_add(
                    &bus.out_l[..frames],
                    &bus.out_r[..frames],
                    ratio,
                    &mut tail[0].sum_l[..frames],
                    &mut tail[0].sum_r[..frames],
                );
            }
        }
    }
}

/// Deliver all sends of `buses[i]` for one tap point. Sidechain sends tap
/// post-insert/pre-fader by convention and feed only the destination's
/// detector buffers. RT-safe.
fn deliver_sends(buses: &mut [Bus], i: usize, frames: usize, pre_fader: bool) {
    let send_count = buses[i].sends.len();
    for k in 0..send_count {
        let slot_pre = buses[i].sends[k].pre_fader;
        let is_sidechain = buses[i].sends[k].sidechain;
        // Sidechain taps are always pre-fader (post-insert).
        if if is_sidechain {
            !pre_fader
        } else {
            slot_pre != pre_fader
        } {
            continue;
        }
        let dest = buses[i].sends[k].dest_index;
        debug_assert!(dest > i, "send destinations follow sources");
        let (head, tail) = buses.split_at_mut(dest);
        let bus = &mut head[i];
        let slot = &mut bus.sends[k];
        let (tap_l, tap_r) = if slot.pre_fader || slot.sidechain {
            (&bus.sum_l, &bus.sum_r)
        } else {
            (&bus.out_l, &bus.out_r)
        };
        let (out_l, out_r) = if slot.sidechain {
            (&mut tail[0].sc_l, &mut tail[0].sc_r)
        } else {
            (&mut tail[0].sum_l, &mut tail[0].sum_r)
        };
        slot.delay.process_add(
            &tap_l[..frames],
            &tap_r[..frames],
            slot.ratio,
            &mut out_l[..frames],
            &mut out_r[..frames],
        );
    }
}
