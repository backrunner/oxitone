//! `oxitone.chorus` — LFO-modulated short delay with feedback, stereo wet
//! width, and 50/50 dry blend (host `mix` scales it further). LFO phase is
//! `f64`, the right channel is offset a quarter cycle. Zero reported latency.

use std::sync::OnceLock;

use oxitone_core::wire::{ParameterMapping, ParameterSmoothing, ParameterUnit};
use oxitone_dsp::ftz::flush_denormal;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use super::{descriptor, param};

const MAX_DELAY_SECONDS: f64 = 0.05;

pub struct ChorusPlugin;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

impl Plugin for ChorusPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        DESCRIPTOR.get_or_init(|| {
            descriptor(
                "oxitone.chorus",
                vec![
                    param(
                        "rateHz",
                        "Rate",
                        ParameterUnit::Hz,
                        0.05,
                        8.0,
                        0.8,
                        ParameterSmoothing::Linear,
                        ParameterMapping::Log,
                    ),
                    param(
                        "depth",
                        "Depth",
                        ParameterUnit::Normalized,
                        0.0,
                        1.0,
                        0.5,
                        ParameterSmoothing::Linear,
                        ParameterMapping::Linear,
                    ),
                    param(
                        "delayMs",
                        "Base Delay",
                        ParameterUnit::Normalized,
                        5.0,
                        30.0,
                        15.0,
                        ParameterSmoothing::Linear,
                        ParameterMapping::Linear,
                    ),
                    param(
                        "feedback",
                        "Feedback",
                        ParameterUnit::Normalized,
                        -0.85,
                        0.85,
                        0.0,
                        ParameterSmoothing::Linear,
                        ParameterMapping::Bipolar,
                    ),
                    param(
                        "width",
                        "Width",
                        ParameterUnit::Normalized,
                        0.0,
                        2.0,
                        1.0,
                        ParameterSmoothing::Linear,
                        ParameterMapping::Linear,
                    ),
                ],
                PluginCapabilities {
                    sidechain_input: false,
                    reports_tail: true,
                },
            )
        })
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(ChorusInstance::new(host.sample_rate, host.max_block_size))
    }
}

struct ChorusInstance {
    sample_rate: f64,
    rate_hz: f64,
    depth: f64,
    delay_ms: f64,
    feedback: f64,
    width: f64,
    lfo_phase: f64,
    lines: [Vec<f32>; 2],
    pos: usize,
    tail: u64,
}

impl ChorusInstance {
    fn new(sample_rate: f64, max_block_size: u32) -> Self {
        let len = (MAX_DELAY_SECONDS * sample_rate) as usize + max_block_size as usize + 2;
        Self {
            sample_rate,
            rate_hz: 0.8,
            depth: 0.5,
            delay_ms: 15.0,
            feedback: 0.0,
            width: 1.0,
            lfo_phase: 0.0,
            lines: [vec![0.0; len], vec![0.0; len]],
            pos: 0,
            tail: 0,
        }
    }

    fn set_parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        match id {
            "rateHz" => self.rate_hz = value.clamp(0.05, 8.0),
            "depth" => self.depth = value.clamp(0.0, 1.0),
            "delayMs" => self.delay_ms = value.clamp(5.0, 30.0),
            "feedback" => self.feedback = value.clamp(-0.85, 0.85),
            "width" => self.width = value.clamp(0.0, 2.0),
            _ => {}
        }
    }
}

#[inline]
fn read_tap(line: &[f32], pos: usize, delay: f64) -> f32 {
    let len = line.len();
    let read = pos as f64 - delay + len as f64;
    let i0 = read as usize % len;
    let i1 = (i0 + 1) % len;
    let frac = read.fract() as f32;
    line[i0] * (1.0 - frac) + line[i1] * frac
}

impl PluginInstance for ChorusInstance {
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) {
        let len = (MAX_DELAY_SECONDS * sample_rate) as usize + max_block_size as usize + 2;
        self.sample_rate = sample_rate;
        self.lines = [vec![0.0; len], vec![0.0; len]];
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        for event in ctx.parameter_events {
            self.set_parameter(event.parameter_id, event.value);
        }
        super::pass_inputs(ctx);
        let frames = ctx.frames;
        let len = self.lines[0].len();
        let base_delay = self.delay_ms / 1000.0 * self.sample_rate;
        let mod_depth = self.depth * 0.008 * self.sample_rate; // ±8 ms sweep
        let phase_inc = self.rate_hz / self.sample_rate;
        let mut ch_phase_l = self.lfo_phase % 1.0;
        let mut ch_phase_r = (self.lfo_phase + 0.25) % 1.0;
        let mut pos = self.pos;
        let fb = self.feedback as f32;
        let apply_width = (self.width - 1.0).abs() > 1e-9;
        let width = self.width as f32;
        let (left, right) = ctx.outputs.split_at_mut(1);
        let out_l = &mut left[0][..frames];
        let out_r = &mut right[0][..frames];
        let (line_l, line_r) = self.lines.split_at_mut(1);
        let mut active = false;
        for n in 0..frames {
            let lfo_l = (ch_phase_l * core::f64::consts::TAU).sin();
            let lfo_r = (ch_phase_r * core::f64::consts::TAU).sin();
            ch_phase_l = (ch_phase_l + phase_inc) % 1.0;
            ch_phase_r = (ch_phase_r + phase_inc) % 1.0;
            let delay_l = (base_delay + mod_depth * (1.0 + lfo_l)).clamp(1.0, (len - 2) as f64);
            let delay_r = (base_delay + mod_depth * (1.0 + lfo_r)).clamp(1.0, (len - 2) as f64);
            let wet_l = read_tap(&line_l[0], pos, delay_l);
            let wet_r = read_tap(&line_r[0], pos, delay_r);
            let dry_l = out_l[n];
            let dry_r = out_r[n];
            active |= dry_l.abs() > 1e-9 || dry_r.abs() > 1e-9;
            line_l[0][pos] = if fb == 0.0 {
                dry_l
            } else {
                flush_denormal(dry_l + wet_l * fb)
            };
            line_r[0][pos] = if fb == 0.0 {
                dry_r
            } else {
                flush_denormal(dry_r + wet_r * fb)
            };
            pos = (pos + 1) % len;
            let (wl, wr) = if apply_width {
                let mid = 0.5 * (wet_l + wet_r);
                let side = 0.5 * (wet_l - wet_r) * width;
                (mid + side, mid - side)
            } else {
                (wet_l, wet_r)
            };
            out_l[n] = 0.5 * (dry_l + wl);
            out_r[n] = 0.5 * (dry_r + wr);
        }
        self.pos = pos;
        self.lfo_phase = (self.lfo_phase + phase_inc * frames as f64) % 1.0;
        let max_delay_frames = ((self.delay_ms + 16.0) * 0.001 * self.sample_rate).ceil();
        self.tail = if active {
            if self.feedback.abs() > 1e-4 {
                let cycles = (-100.0 / (20.0 * self.feedback.abs().log10())).ceil();
                (max_delay_frames * cycles).clamp(max_delay_frames, self.sample_rate * 10.0) as u64
            } else {
                max_delay_frames as u64
            }
        } else {
            self.tail.saturating_sub(frames as u64)
        };
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.fill(0.0);
        }
        self.pos = 0;
        self.lfo_phase = 0.0;
        self.tail = 0;
    }

    fn tail_frames(&self) -> u64 {
        self.tail
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
