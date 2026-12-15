//! Self-contained drum-machine example exported through the safe `oxitone-plugin` SDK.
#![forbid(unsafe_code)]

mod metadata;
#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;
mod voice;

use oxitone_plugin::{
    HostContext, NoteEventKind, Plugin, PluginFault, PluginMeta, ProcessBlock, ValidateContext,
};
use voice::Voice;

pub struct Machine {
    voices: [Voice; 4],
    rate: f64,
    level: f64,
    current_level: f64,
    level_smooth: f64,
    decay: f64,
    noise: u32,
    tone: [f64; 10],
}

impl Machine {
    fn new(sample_rate: f64) -> Self {
        let rate = if sample_rate.is_finite() && (8_000.0..=768_000.0).contains(&sample_rate) {
            sample_rate
        } else {
            48_000.0
        };
        let mut machine = Self {
            voices: [Voice::default(); 4],
            rate,
            level: 0.8,
            current_level: 0.8,
            level_smooth: 1.0 - (-1.0 / (0.005 * rate)).exp(),
            decay: 1.0,
            noise: 0,
            tone: [48.0, 130.0, 0.0, 185.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0],
        };
        machine.reset_state();
        machine
    }

    fn from_initial(
        sample_rate: f64,
        initial: &[oxitone_plugin::OxiInitialParamV1],
    ) -> Option<Self> {
        let mut machine = Self::new(sample_rate);
        for param in initial {
            machine
                .apply_param(param.parameter_index as usize, param.value, true)
                .ok()?;
        }
        machine.reset_state();
        Some(machine)
    }

    fn reset_state(&mut self) {
        self.voices.fill(Voice::default());
        self.noise = 0x6d2b_79f5;
        self.current_level = self.level;
        self.level_smooth = 1.0 - (-1.0 / (0.005 * self.rate)).exp();
    }

    fn apply_param(&mut self, index: usize, raw_value: f64, snap: bool) -> Result<(), PluginFault> {
        let spec = Self::META.params_slice().get(index).ok_or(PluginFault)?;
        if !raw_value.is_finite() {
            return Err(PluginFault);
        }
        let value = raw_value.clamp(spec.min(), spec.max());
        match index {
            0 => {
                self.level = value;
                if snap || !self.voices.iter().any(Voice::is_active) {
                    self.current_level = value;
                }
            }
            1 => self.decay = value,
            _ => self.tone[index - 2] = value,
        }
        Ok(())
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
        let diff = self.level - self.current_level;
        if diff.abs() > 1e-12 {
            self.current_level += self.level_smooth * diff;
        } else {
            self.current_level = self.level;
        }
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let noise = f64::from(self.noise) / f64::from(u32::MAX) * 2.0 - 1.0;
        let mut output = [0.0; 2];
        for (pad, voice) in self.voices.iter_mut().enumerate() {
            let value = voice.tick(pad, self.rate, noise, &self.tone) * self.current_level;
            let pan = [0.0, -0.08, 0.28, 0.35][pad];
            output[0] += (value * (1.0 - pan) * 0.5) as f32;
            output[1] += (value * (1.0 + pan) * 0.5) as f32;
        }
        output
    }
}

impl Plugin for Machine {
    const META: PluginMeta = metadata::META;

    fn create(host: HostContext<'_>) -> Option<Self> {
        if !host.resources.is_empty() || !host.state_bytes.is_empty() || host.state_schema.is_some()
        {
            return None;
        }
        Self::from_initial(host.sample_rate, host.initial_parameters)
    }

    fn validate_config(ctx: ValidateContext<'_>) -> Result<(), &'static str> {
        if ctx.has_state || !ctx.state_bytes.is_empty() {
            return Err("example.drums does not accept structured state");
        }
        if !ctx.resource_bindings.is_empty() {
            return Err("example.drums does not accept sample resources");
        }
        let mut machine = Self::new(48_000.0);
        for param in ctx.initial_parameters {
            machine
                .apply_param(param.parameter_index as usize, param.value, true)
                .map_err(|_| "invalid example.drums parameter")?;
        }
        Ok(())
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
        let [left, right] = &mut *block.outputs else {
            return Err(PluginFault);
        };
        if !block.inputs.is_empty() || left.len() < block.frames || right.len() < block.frames {
            return Err(PluginFault);
        }
        for ev in block.parameters {
            if !ev.value.is_finite()
                || (ev.parameter_index as usize) >= Self::META.params_slice().len()
            {
                return Err(PluginFault);
            }
        }
        let params_sorted = block
            .parameters
            .windows(2)
            .all(|w| w[0].frame_offset <= w[1].frame_offset);
        let notes_sorted = block
            .notes
            .windows(2)
            .all(|w| w[0].frame_offset <= w[1].frame_offset);
        let mut parameter = 0;
        let mut note = 0;
        for frame in 0..block.frames {
            let frame_u32 = frame as u32;
            // One-shots ignore note-off; parameters must precede note-on at this frame.
            // Out-of-range `frame_offset >= frames` events are safely ignored.
            if params_sorted {
                while parameter < block.parameters.len() {
                    let event = block.parameters[parameter];
                    if event.frame_offset > frame_u32 {
                        break;
                    }
                    if event.frame_offset == frame_u32 {
                        self.apply_param(event.parameter_index as usize, event.value, false)?;
                    }
                    parameter += 1;
                }
            } else {
                for event in block.parameters {
                    if event.frame_offset == frame_u32 {
                        self.apply_param(event.parameter_index as usize, event.value, false)?;
                    }
                }
            }
            if notes_sorted {
                while note < block.notes.len() {
                    let event = block.notes[note];
                    if event.frame_offset > frame_u32 {
                        break;
                    }
                    if event.frame_offset == frame_u32
                        && event.kind == NoteEventKind::NoteOn
                        && event.velocity.is_finite()
                    {
                        self.trigger(event.pitch, event.velocity.clamp(0.0, 1.0));
                    }
                    note += 1;
                }
            } else {
                for event in block.notes {
                    if event.frame_offset == frame_u32
                        && event.kind == NoteEventKind::NoteOn
                        && event.velocity.is_finite()
                    {
                        self.trigger(event.pitch, event.velocity.clamp(0.0, 1.0));
                    }
                }
            }
            let output = self.tick();
            left[frame] = output[0];
            right[frame] = output[1];
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.reset_state();
    }

    fn tail_frames(&self) -> u64 {
        self.voices
            .iter()
            .map(Voice::tail_frames)
            .max()
            .unwrap_or(0)
    }
}

oxitone_plugin::export_plugin!(Machine);
