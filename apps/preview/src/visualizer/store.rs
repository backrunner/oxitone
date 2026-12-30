//! UI-thread store consuming per-insert lock-free visualizer taps at ~30 fps.
use super::{
    fft::FftScratch, loudness::LoudnessState, oscilloscope::OscilloscopeState,
    spectrogram::SpectrogramState, spectrum::SpectrumState, vectorscope::VectorscopeState, Params,
};
use crate::{engine::model::ViewProject, plugin::details::DetailTarget};
use oxitone_core::wire::EffectRef;
use oxitone_render::preview::InsertTapSlot;
use std::collections::{HashMap, HashSet};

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
    /// Only for the offline gallery's stereo fixture. Wait for the visible panel,
    /// not the transport or a second, silent instance of the same effect.
    pub(crate) fn ready_for_capture(&self) -> bool {
        match self {
            Self::Spectrum(s) => s.peak().is_some_and(|(_, db)| db > -90.),
            Self::Oscilloscope(s) => s.rms() > 1e-4,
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

pub struct VisualizerStore {
    pub tick: u64,
    epoch: u64,
    fft: FftScratch,
    scratch: Vec<f32>,
    pub states: HashMap<String, AnalyzerState>,
}

impl Default for VisualizerStore {
    fn default() -> Self {
        Self {
            tick: 0,
            epoch: 0,
            fft: FftScratch::default(),
            scratch: vec![0.0; 16_384],
            states: HashMap::new(),
        }
    }
}

impl VisualizerStore {
    pub fn reset_loudness(&mut self, identity: &str) {
        if let Some(AnalyzerState::Loudness(state)) = self.states.get_mut(identity) {
            state.reset();
        }
    }

    pub fn update(&mut self, project: &ViewProject, epoch: u64, playing: bool) {
        if epoch != self.epoch {
            self.epoch = epoch;
            for state in self.states.values_mut() {
                if let AnalyzerState::Loudness(l) = state {
                    l.reset();
                }
            }
        }
        let sample_rate = project.snapshot.sample_rate;
        let sr_f64 = f64::from(sample_rate);
        let mut active = HashSet::new();
        let mut any_updated = false;
        for node in &project.telemetry.inserts {
            let key = node.instance_id.clone().unwrap_or_else(|| {
                let target = match &node.slot {
                    InsertTapSlot::Channel { channel_id, slot } => {
                        DetailTarget::ChannelInsert(channel_id.clone(), *slot)
                    }
                    InsertTapSlot::Bus { bus_id, slot } => {
                        DetailTarget::BusInsert(bus_id.clone(), *slot)
                    }
                };
                format!("legacy:{target:?}")
            });
            active.insert(key.clone());
            let entry = self
                .states
                .entry(key)
                .or_insert_with(|| match node.plugin_id.as_str() {
                    "oxitone.spectrum" => AnalyzerState::Spectrum(SpectrumState::default()),
                    "oxitone.oscilloscope" => {
                        AnalyzerState::Oscilloscope(OscilloscopeState::default())
                    }
                    "oxitone.vectorscope" => {
                        AnalyzerState::Vectorscope(VectorscopeState::new(sample_rate))
                    }
                    "oxitone.spectrogram" => {
                        AnalyzerState::Spectrogram(SpectrogramState::default())
                    }
                    _ => AnalyzerState::Loudness(Box::new(LoudnessState::new(sample_rate))),
                });

            let effect = find_effect(&project.snapshot, &node.slot);
            let frozen =
                effect.is_some_and(|e| e.parameters.get("freeze").is_some_and(|&v| v >= 0.5));
            let bypassed = node
                .tap
                .effective_bypass(effect.and_then(|e| e.bypass).unwrap_or(false));
            let count = node.tap.read_frames(&mut self.scratch);
            if count == 0 || frozen || bypassed || !playing {
                continue;
            }
            any_updated = true;
            let frames = &self.scratch[..count * 2];
            let p = Params::from_effect(effect);
            match entry {
                AnalyzerState::Spectrum(s) => s.push(frames, sr_f64, &mut self.fft, &p),
                AnalyzerState::Oscilloscope(s) => s.push(frames, sr_f64),
                AnalyzerState::Vectorscope(s) => s.push(frames),
                AnalyzerState::Spectrogram(s) => s.push(frames, sr_f64, &mut self.fft, &p),
                AnalyzerState::Loudness(s) => s.push(frames, sample_rate),
            }
        }
        self.states.retain(|key, _| active.contains(key));
        if any_updated {
            self.tick = self.tick.wrapping_add(1);
        }
    }
}

fn find_effect<'a>(
    snapshot: &'a oxitone_core::wire::ProjectSnapshot,
    slot: &InsertTapSlot,
) -> Option<&'a EffectRef> {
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
