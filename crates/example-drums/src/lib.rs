//! Self-contained drum-machine example exported through the safe `oxitone-plugin` SDK.
#![forbid(unsafe_code)]

mod metadata;
#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;
mod voice;

use oxitone_plugin::{HostContext, NoteEventKind, Plugin, PluginFault, PluginMeta, ProcessBlock};
use voice::Voice;

pub struct Machine {
    voices: [Voice; 4],
    rate: f64,
    level: f64,
    decay: f64,
    noise: u32,
    tone: [f64; 10],
}

impl Machine {
    fn reset_state(&mut self) {
        self.voices.fill(Voice::default());
        self.noise = 0x6d2b_79f5;
    }

    fn trigger(&mut self, pitch: u8, velocity: f32) {
        let pad = match pitch {
            36 => 0,
            38 => 1,
            42 => {
                self.voices[3].choke(self.rate);
                2
            }
            46 => 3,
            _ => return,
        };
        self.voices[pad].trigger(pad, velocity, self.rate, self.decay * self.tone[5 + pad]);
    }

    fn tick(&mut self) -> [f32; 2] {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let noise = f64::from(self.noise) / f64::from(u32::MAX) * 2.0 - 1.0;
        let mut output = [0.0; 2];
        for (pad, voice) in self.voices.iter_mut().enumerate() {
            let value = voice.tick(pad, self.rate, noise, &self.tone) * self.level;
            let pan = [0.0, -0.08, 0.28, 0.35][pad];
            output[0] += (value * (1.0 - pan) * 0.5) as f32;
            output[1] += (value * (1.0 + pan) * 0.5) as f32;
        }
        output
    }
}

impl Plugin for Machine {
    const META: PluginMeta = metadata::META;

    fn create(_host: HostContext<'_>) -> Option<Self> {
        let mut machine = Self {
            voices: [Voice::default(); 4],
            rate: 48_000.0,
            level: 0.8,
            decay: 1.0,
            noise: 0,
            tone: [48.0, 130.0, 0.0, 185.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0],
        };
        machine.reset_state();
        Some(machine)
    }

    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) -> Result<(), PluginFault> {
        if !sample_rate.is_finite()
            || !(8_000.0..=768_000.0).contains(&sample_rate)
            || max_block_size == 0
            || max_block_size > 65_536
        {
            return Err(PluginFault);
        }
        self.rate = sample_rate;
        self.reset_state();
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) -> Result<(), PluginFault> {
        if block.outputs.len() != 2 || !block.inputs.is_empty() {
            return Err(PluginFault);
        }
        let mut parameter = 0;
        let mut note = 0;
        for frame in 0..block.frames {
            let frame_u32 = frame as u32;
            // One-shots ignore note-off; parameters must precede note-on at this frame.
            while parameter < block.parameters.len() {
                let event = block.parameters[parameter];
                if event.frame_offset != frame_u32 {
                    break;
                }
                let index = event.parameter_index as usize;
                let spec = Self::META.params_slice().get(index).ok_or(PluginFault)?;
                let value = event.value.clamp(spec.min(), spec.max());
                match index {
                    0 => self.level = value,
                    1 => self.decay = value,
                    _ => self.tone[index - 2] = value,
                }
                parameter += 1;
            }
            while note < block.notes.len() {
                let event = block.notes[note];
                if event.frame_offset != frame_u32 {
                    break;
                }
                if event.kind == NoteEventKind::NoteOn {
                    self.trigger(event.pitch, event.velocity);
                }
                note += 1;
            }
            let output = self.tick();
            block.outputs[0][frame] = output[0];
            block.outputs[1][frame] = output[1];
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.reset_state();
    }

    fn tail_frames(&self) -> u64 {
        self.voices.iter().map(|v| v.remaining).max().unwrap_or(0)
    }
}

oxitone_plugin::export_plugin!(Machine);
