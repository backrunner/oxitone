//! Mixer buses, metronome and the master limiter: everything after the channel strips.
use super::*;
use oxitone_core::OxitoneError;
use oxitone_graph::execution::{Execution, ProcessPosition};

impl RenderGraph {
    /// Fill `limited_l`/`limited_r` from the processed channels. RT-safe.
    pub(super) fn process_master<E: Execution>(
        &mut self,
        frames: usize,
        cur: u64,
        position: &ProcessPosition,
    ) -> Result<(), OxitoneError> {
        let sample_rate = self.sample_rate;

        // Mixer buses (inputs in channel order: part of the deterministic
        // summation order; pre-resolved bus indices avoid map lookups).
        let inputs = self.channels.iter().flat_map(|channel| {
            std::iter::once(IndexedChannelInput {
                bus_index: channel.bus_index,
                left: &channel.delayed_l[..frames],
                right: &channel.delayed_r[..frames],
            })
            .chain(
                channel
                    .output_routes
                    .iter()
                    .map(move |route| route.input(frames)),
            )
        });
        if self.mixer.has_parallel_level() {
            self.mixer.process_indexed_parallel_with::<E>(
                inputs,
                &mut self.master_l[..frames],
                &mut self.master_r[..frames],
                position,
                crate::parallel::RtPool::global(),
            )?;
        } else {
            self.mixer.process_indexed_with::<E>(
                inputs,
                &mut self.master_l[..frames],
                &mut self.master_r[..frames],
                position,
            )?;
        }

        // Metronome (pre-limiter), then the master protection limiter.
        if let Some(metronome) = &mut self.metronome {
            for slot in &mut self.metro_l[..frames] {
                *slot = 0.0;
            }
            for slot in &mut self.metro_r[..frames] {
                *slot = 0.0;
            }
            let (metro_l, metro_r, master_l, master_r) = (
                &mut self.metro_l,
                &mut self.metro_r,
                &mut self.master_l,
                &mut self.master_r,
            );
            metronome.render_add(
                &self.plan,
                cur,
                &mut metro_l[..frames],
                &mut metro_r[..frames],
            );
            for i in 0..frames {
                master_l[i] += metro_l[i];
                master_r[i] += metro_r[i];
            }
        }
        match &mut self.limiter {
            Some(limiter) => {
                let inputs: [&[f32]; 2] = [&self.master_l[..frames], &self.master_r[..frames]];
                let mut outputs: [&mut [f32]; 2] =
                    [&mut self.limited_l[..frames], &mut self.limited_r[..frames]];
                let mut ctx = oxitone_graph::ProcessContext {
                    frames,
                    sample_rate,
                    inputs: &inputs,
                    outputs: &mut outputs,
                    note_events: &[],
                    parameter_events: &[],
                    sidechain: None,
                    transport: None,
                };
                limiter.process(&mut ctx);
            }
            None => {
                self.limited_l[..frames].copy_from_slice(&self.master_l[..frames]);
                self.limited_r[..frames].copy_from_slice(&self.master_r[..frames]);
            }
        }
        Ok(())
    }
}
