//! Channels that take part in a render: disabled tracks rest, and one track can play alone.
use super::*;

impl RenderGraph {
    /// Indices of the channels played by `track_id`, including those reached through MIDI routes.
    fn track_channels(&self, track_id: &str) -> Vec<usize> {
        let mut member: Vec<bool> = self
            .channels
            .iter()
            .map(|channel| {
                self.channel_tracks
                    .get(&channel.id)
                    .is_some_and(|tracks| tracks.iter().any(|id| id == track_id))
            })
            .collect();
        if let Some(routing) = &self.plan.midi_routing {
            // Sources come before their destinations, so one pass follows whole chains.
            for &source in &routing.order {
                if !member[source] {
                    continue;
                }
                for &destination in routing.routes[source].iter().flat_map(|r| &r.destinations) {
                    member[destination] = true;
                }
            }
        }
        member
            .iter()
            .enumerate()
            .filter_map(|(index, member)| member.then_some(index))
            .collect()
    }

    /// Control thread, before rendering. Rest every channel the track does not play, so a large
    /// project costs no more than the track itself. MIDI routes keep all their channels running.
    pub(crate) fn play_only_track(&mut self, track_id: &str) {
        if self.plan.midi_routing.is_some() {
            return;
        }
        let member = self.track_channels(track_id);
        for (index, channel) in self.channels.iter_mut().enumerate() {
            channel.dormant = !member.contains(&index);
        }
    }

    /// Control thread, before rendering. Take the output after the track's channel faders, ahead
    /// of every bus. Returns the alignment delay carried by that signal, in frames.
    pub(crate) fn tap_track(&mut self, track_id: &str) -> u64 {
        self.tap = Some(self.track_channels(track_id));
        self.channel_latency
    }

    /// Sum the tapped channels in place of the mixer, in channel order.
    pub(super) fn mix_tap(&mut self, frames: usize) {
        self.limited_l[..frames].fill(0.0);
        self.limited_r[..frames].fill(0.0);
        for &index in self.tap.iter().flatten() {
            let channel = &self.channels[index];
            let main = (&channel.delayed_l, &channel.delayed_r);
            let routes = channel
                .output_routes
                .iter()
                .map(|r| (&r.delayed_l, &r.delayed_r));
            for (left, right) in std::iter::once(main).chain(routes) {
                for i in 0..frames {
                    self.limited_l[i] += left[i];
                    self.limited_r[i] += right[i];
                }
            }
        }
    }
}
