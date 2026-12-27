//! Plugin delay compensation (02-domain-spec.md §PDC, 03-audio-runtime-spec
//! §DSP 处理顺序). Every path converging on a bus is aligned to the longest
//! path with a preallocated integer compensation delay on each incoming
//! edge; sidechain detector edges are aligned by the same rule. The
//! compensation delays are ordinary preallocated delay nodes participating
//! in the same topological order.

use std::collections::BTreeMap;

use oxitone_core::wire::EntityId;
use oxitone_dsp::ftz::flush_denormal;
use oxitone_graph::topology::MixerRouting;

/// Static PDC plan for one compiled mixer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcPlan {
    /// Delay for direct Channel contributions at each bus's input.
    pub bus_input_latency: BTreeMap<EntityId, u64>,
    /// Compensation delay per routing edge, keyed by (source, destination,
    /// sidechain) — the same key order `MixerRouting::edges` is sorted by.
    pub edge_delays: BTreeMap<(EntityId, EntityId, bool), u64>,
    /// Latency at each bus's output taps (insert-chain latency included).
    pub bus_output_latency: BTreeMap<EntityId, u64>,
    /// Total graph latency: the Master bus output latency.
    pub graph_latency_frames: u64,
}

/// Compute the PDC plan. `insert_latency` carries each bus's summed insert
/// `latency_frames`; buses missing from the map have zero internal latency.
///
/// In routing order: a bus's input latency is the maximum output latency of
/// its sources; each edge gets `input_latency[dest] - output_latency[src]`
/// compensation frames; a bus's output latency adds its insert latency.
pub fn plan_pdc(routing: &MixerRouting, insert_latency: &BTreeMap<EntityId, u64>) -> PdcPlan {
    let mut incoming: BTreeMap<&str, Vec<&oxitone_graph::topology::RoutingEdge>> = BTreeMap::new();
    for edge in &routing.edges {
        incoming
            .entry(edge.destination.as_str())
            .or_default()
            .push(edge);
    }
    let mut input_latency: BTreeMap<EntityId, u64> = BTreeMap::new();
    let mut output_latency: BTreeMap<EntityId, u64> = BTreeMap::new();
    let mut edge_delays: BTreeMap<(EntityId, EntityId, bool), u64> = BTreeMap::new();
    for bus in &routing.order {
        let in_latency = incoming
            .get(bus.as_str())
            .into_iter()
            .flatten()
            .map(|edge| output_latency.get(&edge.source).copied().unwrap_or(0))
            .max()
            .unwrap_or(0);
        input_latency.insert(bus.clone(), in_latency);
        if let Some(edges) = incoming.get(bus.as_str()) {
            for edge in edges {
                let source_latency = output_latency.get(&edge.source).copied().unwrap_or(0);
                edge_delays.insert(
                    (
                        edge.source.clone(),
                        edge.destination.clone(),
                        edge.sidechain,
                    ),
                    in_latency - source_latency,
                );
            }
        }
        output_latency.insert(
            bus.clone(),
            in_latency + insert_latency.get(bus).copied().unwrap_or(0),
        );
    }
    let graph_latency_frames = routing
        .order
        .last()
        .and_then(|master| output_latency.get(master))
        .copied()
        .unwrap_or(0);
    PdcPlan {
        bus_input_latency: input_latency,
        edge_delays,
        bus_output_latency: output_latency,
        graph_latency_frames,
    }
}

/// Stereo integer compensation delay. Preallocated at compile time;
/// `process_add` is RT-safe. The line is always fed, even when the send
/// ratio is zero, so alignment survives ratio automation.
pub struct DelayLine {
    left: Vec<f32>,
    right: Vec<f32>,
    pos: usize,
    delay: usize,
}

impl DelayLine {
    /// Allocate for up to `max_delay` frames plus one block.
    pub fn new(max_delay: usize, max_block: usize) -> Self {
        let len = max_delay + max_block + 1;
        Self {
            left: vec![0.0; len],
            right: vec![0.0; len],
            pos: 0,
            delay: 0,
        }
    }

    /// Control thread: set the compensation delay in frames.
    pub fn set_delay(&mut self, delay: usize) {
        debug_assert!(delay < self.left.len());
        self.delay = delay.min(self.left.len() - 1);
    }

    pub fn delay_frames(&self) -> usize {
        self.delay
    }

    pub fn reset(&mut self) {
        self.left.fill(0.0);
        self.right.fill(0.0);
        self.pos = 0;
    }

    /// Push the input and accumulate the delayed signal × `gain` into
    /// `out_left`/`out_right`. RT-safe.
    pub fn process_add(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        gain: f32,
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) {
        self.process_add_to(in_left, in_right, gain, out_left, out_right);
    }

    /// Widen before multiplying when the destination is a mixing accumulator.
    /// Delay history contains the unscaled source, already planar float32.
    pub(crate) fn process_add_to<T>(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        gain: f32,
        out_left: &mut [T],
        out_right: &mut [T],
    ) where
        T: Copy + From<f32> + std::ops::AddAssign + std::ops::Mul<Output = T>,
    {
        let frames = in_left.len();
        if frames == 0 {
            return;
        }
        let delay = self.delay;
        if delay == 0 {
            if gain == 1.0 {
                for n in 0..frames {
                    out_left[n] += T::from(in_left[n]);
                    out_right[n] += T::from(in_right[n]);
                }
            } else if gain != 0.0 {
                for n in 0..frames {
                    out_left[n] += T::from(in_left[n]) * T::from(gain);
                    out_right[n] += T::from(in_right[n]) * T::from(gain);
                }
            }
            return;
        }
        let len = self.left.len();
        let mut pos = self.pos;
        let mut read = if pos >= delay {
            pos - delay
        } else {
            pos + len - delay
        };
        let mut done = 0;
        while done < frames {
            // Keep `chunk <= delay` so the read range `[read, read + chunk)`
            // never overlaps `[pos, pos + chunk)` within the same chunk.
            let chunk = (frames - done).min(delay).min(len - pos).min(len - read);
            let src_l = &in_left[done..done + chunk];
            let src_r = &in_right[done..done + chunk];
            let dst_l = &mut out_left[done..done + chunk];
            let dst_r = &mut out_right[done..done + chunk];
            if gain == 1.0 {
                for i in 0..chunk {
                    dst_l[i] += T::from(self.left[read + i]);
                    dst_r[i] += T::from(self.right[read + i]);
                }
            } else if gain != 0.0 {
                for i in 0..chunk {
                    dst_l[i] += T::from(self.left[read + i]) * T::from(gain);
                    dst_r[i] += T::from(self.right[read + i]) * T::from(gain);
                }
            }
            for i in 0..chunk {
                self.left[pos + i] = flush_denormal(src_l[i]);
                self.right[pos + i] = flush_denormal(src_r[i]);
            }
            pos += chunk;
            if pos == len {
                pos = 0;
            }
            read += chunk;
            if read == len {
                read = 0;
            }
            done += chunk;
        }
        self.pos = pos;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/runtime/pdc.rs"]
mod tests;
