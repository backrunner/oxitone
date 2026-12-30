//! Identical source slices for the oscillator plot and its direct position controls.
use crate::plugin::{
    details::PluginDetails,
    layout::{model::Control, synth::visibility::value},
};
use oxitone_instruments::wavetable::{preview_cycle, BANK_LABELS};
use serde_json::Value;

/// The position and voice count leave the table itself unchanged. Imported
/// samples/frames belong to a single accepted project and oscillator slot.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Shape {
    wave: usize,
    target: usize,
    bank: usize,
    warp_mode: usize,
    warp: f32,
    phase: f64,
}

pub(crate) struct WaveSource<'a> {
    pub(super) shape: Shape,
    frames: Option<&'a Vec<Value>>,
    pcm: Option<&'a Vec<Value>>,
    layer: Option<&'a Value>,
    pub position: f64,
    pub voices: usize,
}

impl<'a> WaveSource<'a> {
    pub fn new(control: &Control, details: &'a PluginDetails) -> Option<Self> {
        let Control::Oscillator {
            wave,
            morph_to,
            position,
            phase,
            unison,
            bank,
            warp_mode,
            warp,
            ..
        } = control
        else {
            return None;
        };
        let get = |id: &Option<String>| id.as_ref().map_or(0., |id| value(details, id));
        let bank = get(bank) as usize;
        let osc = position.split_once('.').map(|(id, _)| id);
        let frames = osc
            .filter(|_| bank == 0)
            .and_then(|id| details.state.as_ref()?.get(id)?.as_array())
            .filter(|frames| !frames.is_empty());
        let layer = osc.and_then(|id| details.state.as_ref()?.get("layers")?.get(id));
        let pcm = layer
            .and_then(|layer| layer.get("source")?.get("pcm")?.as_array())
            .filter(|samples| !samples.is_empty());
        Some(Self {
            shape: Shape {
                wave: value(details, wave) as usize,
                target: value(details, morph_to) as usize,
                bank,
                warp_mode: get(warp_mode) as usize,
                warp: get(warp) as f32,
                phase: value(details, phase),
            },
            frames,
            pcm,
            layer,
            position: value(details, position),
            voices: value(details, unison) as usize,
        })
    }

    pub(super) fn phase(&self) -> f64 {
        self.shape.phase
    }

    pub fn title(&self) -> String {
        let names = ["Sine", "Saw", "Square", "Triangle", "Organ", "Glass"];
        if let Some(pcm) = self.pcm {
            let mode = match self
                .layer
                .and_then(|v| v.get("source")?.get("mode")?.as_str())
            {
                Some("extract") => "Extract",
                Some("spectral") => "Spectral",
                _ => "Granular",
            };
            format!("{mode} · {} samples", pcm.len())
        } else if let Some(frames) = self.frames {
            format!("Custom · {} frames", frames.len())
        } else if self.shape.bank == 0 {
            format!(
                "{} → {}",
                names[self.shape.wave.min(5)],
                names[self.shape.target.min(5)]
            )
        } else {
            BANK_LABELS[self.shape.bank.min(BANK_LABELS.len() - 1)].to_string()
        }
    }

    pub fn source_note(&self) -> Option<&'static str> {
        if self.pcm.is_some() {
            Some("Source PCM")
        } else if self
            .layer
            .is_some_and(|v| v.get("spectralWarp").is_some() || v.get("warp2").is_some())
        {
            Some("Before additional warp")
        } else if self.frames.is_some() {
            Some("Source frames")
        } else {
            None
        }
    }

    pub fn cycle(&self, blend: f32) -> Vec<f32> {
        if let Some(pcm) = self.pcm {
            let size = pcm.len().min(512);
            let start = ((pcm.len() - size) as f32 * blend.clamp(0., 1.)) as usize;
            return (0..=256)
                .map(|k| pcm[start + k * (size - 1) / 256].as_f64().unwrap_or(0.) as f32)
                .collect();
        }
        if let Some(frames) = self.frames {
            return source_cycle(frames, blend, self.shape.phase);
        }
        preview_cycle(
            self.shape.bank,
            self.shape.wave,
            self.shape.target,
            blend,
            self.shape.phase,
            self.shape.warp_mode,
            self.shape.warp,
        )
    }
}

/// Display the imported source before DC removal, mip limiting and phase warp.
fn source_cycle(frames: &[serde_json::Value], position: f32, phase: f64) -> Vec<f32> {
    let at = position.clamp(0., 1.) * (frames.len() - 1) as f32;
    let frame = at as usize;
    (0..=256)
        .map(|i| {
            let sample = |index: usize| {
                let Some(data) = frames[index].as_array().filter(|s| !s.is_empty()) else {
                    return 0.;
                };
                let offset = (phase + i as f64 / 256.).rem_euclid(1.) * data.len() as f64;
                let value = |j: usize| data[j % data.len()].as_f64().unwrap_or_default() as f32;
                let x = value(offset as usize);
                x + (value(offset as usize + 1) - x) * offset.fract() as f32
            };
            let first = sample(frame);
            first + (sample((frame + 1).min(frames.len() - 1)) - first) * at.fract()
        })
        .collect()
}
