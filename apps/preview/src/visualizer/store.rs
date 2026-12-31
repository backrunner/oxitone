//! UI-thread store consuming per-insert lock-free visualizer taps at ~30 fps.
use super::{
    fft::FftScratch, loudness::LoudnessState, oscilloscope::OscilloscopeState,
    spectrogram::SpectrogramState, spectrum::SpectrumState, vectorscope::VectorscopeState, Params,
};
use crate::plugin::details::DetailTarget;
use oxitone_core::wire::{EffectRef, ProjectSnapshot};
use oxitone_render::preview::{InsertTapNode, InsertTapSlot};
use std::collections::HashMap;

#[cfg(test)]
#[path = "../../tests/unit/visualizer/store.rs"]
mod tests;

pub enum AnalyzerState {
    Spectrum(SpectrumState),
    Oscilloscope(OscilloscopeState),
    Vectorscope(VectorscopeState),
    Spectrogram(SpectrogramState),
    Loudness(Box<LoudnessState>),
}

impl AnalyzerState {
    fn attach(plugin: &str, previous: Option<Self>, rate: u32) -> Option<Self> {
        use AnalyzerState::*;
        Some(match (plugin, previous) {
            ("oxitone.spectrum", Some(state @ Spectrum(_)))
            | ("oxitone.oscilloscope", Some(state @ Oscilloscope(_)))
            | ("oxitone.vectorscope", Some(state @ Vectorscope(_)))
            | ("oxitone.spectrogram", Some(state @ Spectrogram(_)))
            | ("oxitone.loudness", Some(state @ Loudness(_))) => state,
            ("oxitone.spectrum", _) => Spectrum(SpectrumState::default()),
            ("oxitone.oscilloscope", _) => Oscilloscope(OscilloscopeState::default()),
            ("oxitone.vectorscope", _) => Vectorscope(VectorscopeState::new(rate)),
            ("oxitone.spectrogram", _) => Spectrogram(SpectrogramState::default()),
            ("oxitone.loudness", _) => Loudness(Box::new(LoudnessState::new(rate))),
            _ => return None,
        })
    }

    /// Only for the offline gallery's stereo fixture. Wait for the visible panel,
    /// not the transport or a second, silent instance of the same effect.
    pub(crate) fn ready_for_capture(&self) -> bool {
        match self {
            Self::Spectrum(s) => s.peak().is_some_and(|(_, db)| db > -90.),
            Self::Oscilloscope(s) => s.has_signal(),
            Self::Vectorscope(s) => s.meters().is_some_and(|m| m.width_pct > 0.5),
            Self::Spectrogram(s) => s.has_full_signal(),
            Self::Loudness(s) => {
                // The capture project sets a five-second window with 100 ms hops.
                let history = s.tail_history(50);
                history.len() == 50
                    && history
                        .iter()
                        .all(|(m, st)| m.is_finite() && st.is_finite())
            }
        }
    }
}

struct Instance {
    tick: u64,
    state: AnalyzerState,
    gap: bool,
    dropped: u64,
}

impl Instance {
    fn reset_loudness(&mut self) {
        if let AnalyzerState::Loudness(state) = &mut self.state {
            state.reset();
            self.tick = self.tick.wrapping_add(1);
        }
    }
}

pub struct VisualizerStore {
    sample_rate: u32,
    keys: Vec<String>,
    epoch: u64,
    fft: FftScratch,
    scratch: Vec<f32>,
    states: HashMap<String, Instance>,
}

impl Default for VisualizerStore {
    fn default() -> Self {
        Self {
            sample_rate: 0,
            keys: Vec::new(),
            epoch: 0,
            fft: FftScratch::default(),
            scratch: vec![0.0; 16_384],
            states: HashMap::new(),
        }
    }
}

impl VisualizerStore {
    pub fn state(&self, identity: &str) -> Option<&AnalyzerState> {
        self.states.get(identity).map(|entry| &entry.state)
    }

    pub fn tick(&self, identity: &str) -> Option<u64> {
        self.states.get(identity).map(|entry| entry.tick)
    }

    pub fn reset_loudness(&mut self, identity: &str) {
        if let Some(entry) = self.states.get_mut(identity) {
            entry.reset_loudness();
        }
    }

    /// Only a new telemetry graph changes the tap order. A source edit can keep an
    /// instance id but change the analyzer type, even while playback is paused.
    pub fn attach(&mut self, nodes: &[InsertTapNode], sample_rate: u32) {
        let mut previous = std::mem::take(&mut self.states);
        if self.sample_rate != sample_rate {
            previous.clear();
            self.sample_rate = sample_rate;
        }
        self.keys.clear();
        for node in nodes {
            let key = node.instance_id.clone().unwrap_or_else(|| {
                let target = match &node.slot {
                    InsertTapSlot::Channel { channel_id, slot } => {
                        DetailTarget::ChannelInsert(channel_id.clone(), *slot)
                    }
                    InsertTapSlot::Bus { bus_id, slot } => {
                        DetailTarget::BusInsert(bus_id.clone(), *slot)
                    }
                };
                crate::plugin::identity::legacy_key(&target)
            });
            let old = previous.remove(&key).map(|entry| entry.state);
            if let Some(state) = AnalyzerState::attach(&node.plugin_id, old, sample_rate) {
                self.states.insert(
                    key.clone(),
                    Instance {
                        tick: 0,
                        state,
                        gap: true,
                        dropped: node.tap.dropped(),
                    },
                );
            }
            self.keys.push(key);
        }
    }

    pub fn update(
        &mut self,
        snapshot: &ProjectSnapshot,
        nodes: &[InsertTapNode],
        epoch: u64,
        playing: bool,
    ) {
        if epoch != self.epoch {
            self.epoch = epoch;
            for entry in self.states.values_mut() {
                entry.gap = true;
                entry.reset_loudness();
            }
        }
        let sample_rate = snapshot.sample_rate;
        let sr_f64 = f64::from(sample_rate);
        debug_assert_eq!(nodes.len(), self.keys.len());
        for (node, key) in nodes.iter().zip(&self.keys) {
            let Some(entry) = self.states.get_mut(key) else {
                continue;
            };
            // Drain frozen and paused taps too. Resuming must display new audio.
            let count = node.tap.read_frames(&mut self.scratch);
            let effect = find_effect(snapshot, &node.slot);
            let frozen =
                effect.is_some_and(|e| e.parameters.get("freeze").is_some_and(|&v| v >= 0.5));
            let bypassed = node
                .tap
                .effective_bypass(effect.and_then(|e| e.bypass).unwrap_or(false));
            if !playing || frozen || bypassed {
                entry.gap = true;
                entry.dropped = node.tap.dropped();
                continue;
            }
            if count == 0 {
                continue;
            }
            // Never splice raw samples across a gap. Keep completed measurements
            // and the frozen display until we actually receive fresh frames.
            if entry.gap {
                match &mut entry.state {
                    AnalyzerState::Spectrum(s) => s.restart_window(),
                    AnalyzerState::Oscilloscope(s) => s.restart_window(),
                    AnalyzerState::Spectrogram(s) => s.restart_window(),
                    _ => {}
                }
            }
            // A full tap keeps its oldest frames and drops the incoming tail.
            let dropped = node.tap.dropped();
            entry.gap = dropped != entry.dropped;
            entry.dropped = dropped;
            let frames = &self.scratch[..count * 2];
            let p = Params::from_effect(effect);
            match &mut entry.state {
                AnalyzerState::Spectrum(s) => {
                    if !s.push(frames, sr_f64, &mut self.fft, &p) {
                        continue;
                    }
                }
                AnalyzerState::Oscilloscope(s) => s.push(frames, sr_f64),
                AnalyzerState::Vectorscope(s) => s.push(frames),
                AnalyzerState::Spectrogram(s) => {
                    if !s.push(frames, sr_f64, &mut self.fft, &p) {
                        continue;
                    }
                }
                AnalyzerState::Loudness(s) => s.push(frames, sample_rate),
            }
            entry.tick = entry.tick.wrapping_add(1);
        }
    }
}

fn find_effect<'a>(snapshot: &'a ProjectSnapshot, slot: &InsertTapSlot) -> Option<&'a EffectRef> {
    match slot {
        InsertTapSlot::Channel { channel_id, slot } => snapshot
            .channels
            .iter()
            .find(|c| c.id == *channel_id)
            .and_then(|c| c.effect_chain.get(*slot)),
        InsertTapSlot::Bus { bus_id, slot } => snapshot
            .mixer_channels
            .iter()
            .find(|b| b.id == *bus_id)
            .and_then(|b| b.inserts.get(*slot)),
    }
}
