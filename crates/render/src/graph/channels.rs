//! Channel execution preserves ID summation order and uses MIDI dependency order only for processing.
use super::*;
use oxitone_core::OxitoneError;
use oxitone_graph::{
    execution::{Execution, ProcessPosition},
    midi::MAX_MIDI_EVENTS,
};

impl RenderGraph {
    pub(super) fn process_channels<E: Execution>(
        &mut self,
        frames: usize,
        cur: u64,
        position: &ProcessPosition,
        observer: &mut impl Observer,
    ) -> Result<(), OxitoneError> {
        let any_solo = self.respect_solo && self.channels.iter().any(|c| c.solo);
        if self.plan.midi_routing.is_none() {
            let parallel = self.channels.len() >= 4 || (self.isolated && self.channels.len() >= 2);
            if parallel {
                let sample_rate = self.sample_rate;
                let count = self.channels.len();
                let pool = crate::parallel::RtPool::global();
                {
                    let disjoint = crate::parallel::DisjointSlice::new(&mut self.channels);
                    pool.for_each(count, &|i| {
                        // SAFETY: each channel index `0..count` runs at most once.
                        let channel = unsafe { disjoint.get_mut(i) };
                        match channel.awake() {
                            Some(channel) => {
                                channel.process_instrument::<E>(frames, sample_rate, position)
                            }
                            None => Ok(()),
                        }
                    })?;
                }
                observer.instruments(0, &self.channels, frames);
                self.mix_sample_clips(frames, cur, observer);
                {
                    let disjoint = crate::parallel::DisjointSlice::new(&mut self.channels);
                    pool.for_each(count, &|i| {
                        // SAFETY: each channel index `0..count` runs at most once.
                        let channel = unsafe { disjoint.get_mut(i) };
                        if channel.dormant {
                            return Ok(());
                        }
                        let audible = !(channel.mute || (any_solo && !channel.solo));
                        channel.process_chain::<E>(frames, sample_rate, audible, position)
                    })?;
                }
            } else {
                for channel in self.channels.iter_mut().filter_map(ChannelNode::awake) {
                    channel.process_instrument::<E>(frames, self.sample_rate, position)?;
                }
                observer.instruments(0, &self.channels, frames);
                self.mix_sample_clips(frames, cur, observer);
                for channel in self.channels.iter_mut().filter(|c| !c.dormant) {
                    let audible = !(channel.mute || (any_solo && !channel.solo));
                    channel.process_chain::<E>(frames, self.sample_rate, audible, position)?;
                }
            }
            return Ok(());
        }
        // Render each clip/smoother once. Save a channel's clip mix in reusable scratch before
        // its instrument overwrites dry storage, then add it back before inserts.
        for channel in &mut self.channels {
            channel.dry_l[..frames].fill(0.);
            channel.dry_r[..frames].fill(0.);
        }
        self.mix_sample_clips(frames, cur, observer);
        let routing = self.plan.midi_routing.as_ref().unwrap();
        for &source in &routing.order {
            let channel = &mut self.channels[source];
            std::mem::swap(&mut channel.dry_l, &mut self.midi_clip_l);
            std::mem::swap(&mut channel.dry_r, &mut self.midi_clip_r);
            channel.process_instrument::<E>(frames, self.sample_rate, position)?;
            observer.instruments(source, std::slice::from_ref(channel), frames);
            for i in 0..frames {
                channel.dry_l[i] += self.midi_clip_l[i];
                channel.dry_r[i] += self.midi_clip_r[i];
            }
            let audible = !(channel.mute || (any_solo && !channel.solo));
            channel.process_chain::<E>(frames, self.sample_rate, audible, position)?;
            for route in &routing.routes[source] {
                let channel = &self.channels[source];
                let (events, payload) = match route.insert {
                    Some(index) => channel.inserts[index].instance.output_midi(),
                    None => channel.instrument.output_midi(),
                };
                if events.len() > MAX_MIDI_EVENTS
                    || payload.len() > oxitone_core::midi_bytes::MAX_MIDI_PAYLOAD_BYTES
                    || events.iter().any(|e| !e.valid(frames, payload))
                {
                    return Err(OxitoneError::new(
                        "RealtimeFault",
                        "invalid MIDI source output",
                    ));
                }
                let count = events.len();
                if count == 0 {
                    continue;
                }
                for &destination in &route.destinations {
                    let [source, destination] = self
                        .channels
                        .get_disjoint_mut([source, destination])
                        .unwrap();
                    let (events, payload) = match route.insert {
                        Some(index) => source.inserts[index].instance.output_midi(),
                        None => source.instrument.output_midi(),
                    };
                    destination.instrument.stage_midi(events, payload)?;
                }
            }
        }
        Ok(())
    }

    fn mix_sample_clips(&mut self, frames: usize, cur: u64, observer: &mut impl Observer) {
        for channel in &mut self.channels {
            if let Some((_, bl, br)) = &mut channel.clip_delay {
                bl[..frames].fill(0.0);
                br[..frames].fill(0.0);
            }
        }
        // Sample clips: render dry, tone tilt, then mix into each owning
        // channel's pre-insert buffer with smoothed level/gain/pan.
        let tempo = &self.plan.tempo;
        let RenderGraph {
            clips,
            channels,
            clip_l,
            clip_r,
            clip_gain,
            clip_pan,
            ..
        } = self;
        for (index, clip) in clips.iter_mut().enumerate() {
            if !clip.render(cur, frames, tempo, clip_l, clip_r) {
                continue;
            }
            clip.apply_tone(&mut clip_l[..frames], &mut clip_r[..frames]);
            observer.clip(index, &clip_l[..frames], &clip_r[..frames]);
            if clip.level.is_settled() && clip.gain.is_settled() && clip.pan.is_settled() {
                let g = clip.level.value() * clip.gain.value();
                let (gl, gr) = stereo_balance_gains(clip.pan.value());
                let gain_l = g * gl;
                let gain_r = g * gr;
                for &ch in &clip.channels {
                    let node = &mut channels[ch];
                    let (dst_l, dst_r) = match &mut node.clip_delay {
                        Some((_, bl, br)) => (&mut bl[..frames], &mut br[..frames]),
                        None => (&mut node.dry_l[..frames], &mut node.dry_r[..frames]),
                    };
                    for i in 0..frames {
                        dst_l[i] += clip_l[i] * gain_l;
                        dst_r[i] += clip_r[i] * gain_r;
                    }
                }
            } else {
                for i in 0..frames {
                    clip_gain[i] = clip.level.next_sample() * clip.gain.next_sample();
                    clip_pan[i] = clip.pan.next_sample();
                }
                for &ch in &clip.channels {
                    let node = &mut channels[ch];
                    let (dst_l, dst_r) = match &mut node.clip_delay {
                        Some((_, bl, br)) => (&mut bl[..frames], &mut br[..frames]),
                        None => (&mut node.dry_l[..frames], &mut node.dry_r[..frames]),
                    };
                    for i in 0..frames {
                        let (gain_l, gain_r) = stereo_balance_gains(clip_pan[i]);
                        dst_l[i] += clip_l[i] * clip_gain[i] * gain_l;
                        dst_r[i] += clip_r[i] * clip_gain[i] * gain_r;
                    }
                }
            }
        }
        for channel in self.channels.iter_mut().filter(|c| !c.dormant) {
            if let Some((dl, bl, br)) = &mut channel.clip_delay {
                dl.process_add(
                    &bl[..frames],
                    &br[..frames],
                    1.0,
                    &mut channel.dry_l[..frames],
                    &mut channel.dry_r[..frames],
                );
            }
        }
    }
}
