//! Bitwave, an eight-voice chip synthesizer delivered as a standalone OXP.
#![forbid(unsafe_code)]

mod color;
mod controls;
mod headroom;
mod oscillators;
mod voice;

use color::Color;
use controls::{Controls, LEVELS, VOICES};
use headroom::Headroom;
use oxitone_dsp::oversample::{Oversampler4x, LATENCY_4X};
use oxitone_plugin::{
    HostContext, NoteEvent, NoteEventKind, Plugin, PluginFault, PluginMeta, ProcessBlock,
};
use voice::Voice;

const FACTOR: usize = 4;
const CHUNK: usize = 128;
// Synthesis starts in the high-rate band, so only the return filters add delay.
const LATENCY: u64 = LATENCY_4X as u64 / 2;

pub struct Bitwave {
    voices: [Option<Voice>; VOICES],
    controls: Controls,
    rate: f64,
    ratio_b: f64,
    mix: [f64; LEVELS],
    target: [f64; LEVELS],
    ramp: [u32; LEVELS],
    color: Color,
    headroom: Headroom,
    filters: [Oversampler4x; 2],
    pending: u64,
}

impl Default for Bitwave {
    fn default() -> Self {
        Self::new(Controls::default(), 48_000.0)
    }
}

impl Bitwave {
    fn new(controls: Controls, sample_rate: f64) -> Self {
        let host_rate = if sample_rate.is_finite() && (8_000.0..=768_000.0).contains(&sample_rate) {
            sample_rate
        } else {
            48_000.0
        };
        let rate = host_rate * FACTOR as f64;
        Self {
            voices: [None; VOICES],
            controls,
            rate,
            ratio_b: 2.0_f64.powf(controls.interval / 12.0),
            mix: controls.levels(rate),
            target: controls.levels(rate),
            ramp: [0; LEVELS],
            color: Color::default(),
            headroom: Headroom::new(host_rate),
            filters: std::array::from_fn(|_| Oversampler4x::new(CHUNK)),
            pending: 0,
        }
    }

    fn update(&mut self) {
        self.ratio_b = 2.0_f64.powf(self.controls.interval / 12.0);
        for (i, value) in self.controls.levels(self.rate).into_iter().enumerate() {
            if value != self.target[i] {
                self.target[i] = value;
                self.ramp[i] = (self.rate * 0.002).round() as u32;
            }
        }
    }

    fn on(&mut self, note: &NoteEvent) {
        // Slots stay in trigger order. Steal released notes first, oldest first on ties.
        let slot = self
            .voices
            .iter()
            .position(Option::is_none)
            .or_else(|| {
                self.voices
                    .iter()
                    .position(|v| v.is_some_and(|v| v.releasing))
            })
            .unwrap_or(0);
        let steal = self.voices[slot].map(|v| v.last);
        self.voices[slot..].rotate_left(1);
        self.voices[VOICES - 1] = Some(Voice::new(note, &self.controls, self.rate, steal));
    }

    fn off(&mut self, note: &NoteEvent) {
        if let Some(voice) = self.voices.iter_mut().flatten().find(|voice| {
            !voice.releasing
                && voice.pitch == note.pitch
                && (note.event_token == 0 || voice.token == note.event_token)
        }) {
            voice.release();
        }
    }

    fn tick(&mut self) -> [f32; 2] {
        for (i, remaining) in self.ramp.iter_mut().enumerate() {
            if *remaining != 0 {
                self.mix[i] += (self.target[i] - self.mix[i]) / f64::from(*remaining);
                *remaining -= 1;
            }
        }
        let mut sum = [0.0; 4];
        let mut active = false;
        for slot in &mut self.voices {
            let Some(voice) = slot else { continue };
            active = true;
            let signals = voice.tick(&self.controls, self.rate, self.ratio_b);
            for (total, value) in sum.iter_mut().zip(signals) {
                *total += value;
            }
            if voice.finished() {
                *slot = None;
            }
        }
        let [a, b, triangle, noise, width, volume, ..] = self.mix;
        let mid = sum[0] * a + sum[1] * b + sum[2] * triangle + sum[3] * noise;
        let side = (sum[0] * a - sum[1] * b) * width;
        let dry = [(mid + side) * 0.24, (mid - side) * 0.24];
        let stereo = self
            .color
            .tick(dry, &self.mix, self.controls.bits as u32, self.rate, active);
        stereo.map(|signal| (signal * volume) as f32)
    }
}

impl Plugin for Bitwave {
    const META: PluginMeta = controls::META;

    fn create(host: HostContext<'_>) -> Option<Self> {
        let mut controls = Controls::default();
        for param in host.initial_parameters {
            controls.set(param.parameter_index, param.value).ok()?;
        }
        Some(Self::new(controls, host.sample_rate))
    }

    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) -> Result<(), PluginFault> {
        if !(8_000.0..=768_000.0).contains(&sample_rate) || !(1..=65_536).contains(&max_block_size)
        {
            return Err(PluginFault);
        }
        self.rate = sample_rate * FACTOR as f64;
        self.target = self.controls.levels(self.rate);
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        self.voices.fill(None);
        self.mix = self.target;
        self.ramp.fill(0);
        self.color = Color::default();
        self.headroom = Headroom::new(self.rate / FACTOR as f64);
        self.filters.iter_mut().for_each(Oversampler4x::reset);
        self.pending = 0;
    }

    fn latency_frames(&self) -> u64 {
        LATENCY
    }

    fn tail_frames(&self) -> u64 {
        let release = self
            .voices
            .iter()
            .flatten()
            .map(Voice::tail)
            .max()
            .unwrap_or(0);
        let tail = release + self.color.tail(self.rate, release > 0, &self.target);
        if tail == 0 {
            self.pending
        } else {
            tail.div_ceil(FACTOR as u64) + 2 * LATENCY
        }
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) -> Result<(), PluginFault> {
        let [left, right] = &mut *block.outputs else {
            return Err(PluginFault);
        };
        if !block.inputs.is_empty() || left.len() < block.frames || right.len() < block.frames {
            return Err(PluginFault);
        }
        let mut notes = block.notes;
        let mut params = block.parameters;
        for start in (0..block.frames).step_by(CHUNK) {
            let count = CHUNK.min(block.frames - start);
            let mut gains = [0.0; CHUNK];
            for frame in start..start + count {
                let mut group = &notes[..0];
                if notes
                    .first()
                    .is_some_and(|n| n.frame_offset as usize == frame)
                {
                    let count = notes
                        .iter()
                        .take_while(|n| n.frame_offset as usize == frame)
                        .count();
                    (group, notes) = notes.split_at(count);
                    for note in group.iter().filter(|n| n.kind == NoteEventKind::NoteOff) {
                        self.off(note);
                    }
                }
                if params
                    .first()
                    .is_some_and(|p| p.frame_offset as usize == frame)
                {
                    while let Some((p, rest)) = params.split_first() {
                        if p.frame_offset as usize != frame {
                            break;
                        }
                        self.controls.set(p.parameter_index, p.value)?;
                        params = rest;
                    }
                    self.update();
                }
                for note in group.iter().filter(|n| n.kind == NoteEventKind::NoteOn) {
                    self.on(note);
                }
                let mut peak = 0.0_f32;
                for sub in 0..FACTOR {
                    let sample = self.tick();
                    peak = peak.max(sample[0].abs()).max(sample[1].abs());
                    for (filter, value) in self.filters.iter_mut().zip(sample) {
                        filter.synthesis_band(count)[(frame - start) * FACTOR + sub] = value;
                    }
                }
                gains[frame - start] = self.headroom.next(peak);
                self.pending = if peak > 0.0 {
                    2 * LATENCY
                } else {
                    self.pending.saturating_sub(1)
                };
            }
            for (output, filter) in [&mut **left, &mut **right]
                .into_iter()
                .zip(&mut self.filters)
            {
                for (index, sample) in filter.downsample(count).iter().enumerate() {
                    output[start + index] = sample * gains[index];
                }
            }
        }
        if !notes.is_empty() || !params.is_empty() {
            return Err(PluginFault);
        }
        Ok(())
    }
}

oxitone_plugin::export_plugin!(Bitwave);
