//! `oxitone.chorus` — LFO-modulated short delay with dual/4-voice ensemble,
//! feedback, wet low-cut/high-cut filtering, stereo width, and 50/50 dry blend
//! (host `mix` scales it further). LFO phase is `f64`, channels run in
//! quadrature. Zero reported latency.

use std::sync::OnceLock;

use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_dsp::ftz::flush_denormal;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use super::controls::{Control as C, Controls};

const MAX_DELAY_SECONDS: f64 = 0.08;

const TABLE: [C; 8] = [
    C::hz("rateHz", "Rate", 0.05, 8.0, 0.8),
    C::linear("depth", "Depth", 0.0, 1.0, 0.5),
    C::linear("delayMs", "Base Delay", 5.0, 30.0, 15.0),
    C::bipolar("feedback", "Feedback", -0.85, 0.85, 0.0),
    C::linear("width", "Width", 0.0, 2.0, 1.0),
    C::choice("voices", "Voices", 1.0, 0.0),
    C::hz("highpassHz", "Wet Low Cut", 20.0, 1000.0, 20.0),
    C::hz("lowpassHz", "Wet High Cut", 1000.0, 20000.0, 20000.0),
];

pub struct ChorusPlugin;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

impl Plugin for ChorusPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        DESCRIPTOR.get_or_init(|| {
            super::descriptor(
                "oxitone.chorus",
                TABLE.map(C::spec).to_vec(),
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
    controls: Controls<8>,
    lfo_phase: f64,
    lines: [Vec<f32>; 2],
    pos: usize,
    hp: [BiquadF64; 2],
    lp: [BiquadF64; 2],
    last_tone: [f64; 2],
    tick: u8,
    tail: u64,
}

impl ChorusInstance {
    fn new(sample_rate: f64, max_block_size: u32) -> Self {
        let len = (MAX_DELAY_SECONDS * sample_rate) as usize + max_block_size as usize + 2;
        let hp_c = design(
            BiquadKind::Highpass,
            sample_rate,
            20.0f64.min(sample_rate * 0.45),
            std::f64::consts::FRAC_1_SQRT_2,
            0.,
        );
        let lp_c = design(
            BiquadKind::Lowpass,
            sample_rate,
            20000.0f64.min(sample_rate * 0.45),
            std::f64::consts::FRAC_1_SQRT_2,
            0.,
        );
        Self {
            sample_rate,
            controls: Controls::new(&TABLE, sample_rate),
            lfo_phase: 0.0,
            lines: [vec![0.0; len], vec![0.0; len]],
            pos: 0,
            hp: [BiquadF64::new(hp_c), BiquadF64::new(hp_c)],
            lp: [BiquadF64::new(lp_c), BiquadF64::new(lp_c)],
            last_tone: [20.0, 20000.0],
            tick: 0,
            tail: 0,
        }
    }

    fn update_tone(&mut self, hp_hz: f64, lp_hz: f64) {
        if (hp_hz - self.last_tone[0]).abs() > 1e-3 {
            let c = design(
                BiquadKind::Highpass,
                self.sample_rate,
                hp_hz.min(self.sample_rate * 0.45),
                std::f64::consts::FRAC_1_SQRT_2,
                0.,
            );
            for f in &mut self.hp {
                f.set_coeffs(c);
            }
            self.last_tone[0] = hp_hz;
        }
        if (lp_hz - self.last_tone[1]).abs() > 1e-3 {
            let c = design(
                BiquadKind::Lowpass,
                self.sample_rate,
                lp_hz.min(self.sample_rate * 0.45),
                std::f64::consts::FRAC_1_SQRT_2,
                0.,
            );
            for f in &mut self.lp {
                f.set_coeffs(c);
            }
            self.last_tone[1] = lp_hz;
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
        self.controls.set_rate(sample_rate);
        self.lines = [vec![0.0; len], vec![0.0; len]];
        self.last_tone = [-1.0; 2];
        self.update_tone(self.controls.target[6], self.controls.target[7]);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        super::pass_inputs(ctx);
        let frames = ctx.frames;
        let len = self.lines[0].len();
        let max_tap = (len - 2) as f64;
        let mut phase = self.lfo_phase;
        let mut pos = self.pos;
        let (left, right) = ctx.outputs.split_at_mut(1);
        let out_l = &mut left[0][..frames];
        let out_r = &mut right[0][..frames];
        let mut active = false;
        let sr = self.sample_rate;

        for n in 0..frames {
            let v = self.controls.next();
            if (self.tick & 15) == 0 {
                self.update_tone(v[6], v[7]);
            }
            self.tick = self.tick.wrapping_add(1);

            let base_delay = v[2] * 0.001 * sr;
            let mod_depth = v[1] * 0.008 * sr;
            let fb = v[3] as f32;
            let width = v[4] as f32;
            let ensemble = v[5] >= 0.5;
            let use_hp = v[6] > 20.01;
            let use_lp = v[7] < 19999.0;

            let p0 = phase * core::f64::consts::TAU;
            let lfo_l = p0.sin();
            let lfo_r = p0.cos(); // +0.25 cycle quadrature
            phase = (phase + v[0] / sr) % 1.0;

            let d_l1 = (base_delay + mod_depth * (1.0 + lfo_l)).clamp(1.0, max_tap);
            let d_r1 = (base_delay + mod_depth * (1.0 + lfo_r)).clamp(1.0, max_tap);
            let mut wet_l = read_tap(&self.lines[0], pos, d_l1);
            let mut wet_r = read_tap(&self.lines[1], pos, d_r1);

            if ensemble {
                let d_l2 =
                    (base_delay * 1.37 + mod_depth * 0.82 * (1.0 - lfo_l)).clamp(1.0, max_tap);
                let d_r2 =
                    (base_delay * 1.37 + mod_depth * 0.82 * (1.0 - lfo_r)).clamp(1.0, max_tap);
                wet_l = 0.5 * (wet_l + read_tap(&self.lines[0], pos, d_l2));
                wet_r = 0.5 * (wet_r + read_tap(&self.lines[1], pos, d_r2));
            }

            if use_hp {
                wet_l = self.hp[0].next(wet_l);
                wet_r = self.hp[1].next(wet_r);
            } else {
                self.hp[0].reset();
                self.hp[1].reset();
            }
            if use_lp {
                wet_l = self.lp[0].next(wet_l);
                wet_r = self.lp[1].next(wet_r);
            } else {
                self.lp[0].reset();
                self.lp[1].reset();
            }

            let dry_l = out_l[n];
            let dry_r = out_r[n];
            active |= dry_l.abs() > 1e-9 || dry_r.abs() > 1e-9;

            self.lines[0][pos] = if fb == 0.0 {
                dry_l
            } else {
                flush_denormal(dry_l + wet_l * fb)
            };
            self.lines[1][pos] = if fb == 0.0 {
                dry_r
            } else {
                flush_denormal(dry_r + wet_r * fb)
            };
            pos = (pos + 1) % len;

            let (wl, wr) = if (width - 1.0).abs() > 1e-6 {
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
        self.lfo_phase = phase;
        let delay_ms = self.controls.target[2];
        let fb_abs = self.controls.target[3].abs();
        let mult = if self.controls.target[5] >= 0.5 {
            1.37
        } else {
            1.0
        };
        let max_delay_frames = ((delay_ms * mult + 16.0) * 0.001 * sr).ceil();
        self.tail = if active {
            if fb_abs > 1e-4 {
                let cycles = (-100.0 / (20.0 * fb_abs.log10())).ceil();
                (max_delay_frames * cycles).clamp(max_delay_frames, sr * 10.0) as u64
            } else {
                max_delay_frames as u64
            }
        } else {
            self.tail.saturating_sub(frames as u64)
        };
    }

    fn reset(&mut self) {
        self.controls.reset();
        for line in &mut self.lines {
            line.fill(0.0);
        }
        for f in &mut self.hp {
            f.reset();
        }
        for f in &mut self.lp {
            f.reset();
        }
        self.pos = 0;
        self.lfo_phase = 0.0;
        self.tick = 0;
        self.tail = 0;
    }

    fn tail_frames(&self) -> u64 {
        self.tail
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
