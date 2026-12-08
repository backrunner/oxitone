//! `oxitone.gate` — stereo-linked noise gate / ducker with attack, hold,
//! release, hysteresis, attenuation floor (`rangeDb`), filtered sidechain
//! detector (`sidechainHpHz`/`sidechainLpHz`), Duck flip mode, and sidechain
//! audition (`listen`). Zero latency.

use std::sync::OnceLock;

use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_dsp::ftz::flush_denormal;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use crate::effects::controls::{Control as C, Controls};
use crate::effects::{db_to_linear, descriptor};

const BASE: [C; 4] = [
    C::db("thresholdDb", "Threshold", -80.0, 0.0, -40.0),
    C::log("attackMs", "Attack", 0.01, 100.0, 1.0),
    C::linear("holdMs", "Hold", 0.0, 500.0, 50.0),
    C::log("releaseMs", "Release", 1.0, 2000.0, 100.0),
];

const EXTRA: [C; 6] = [
    C::db("hysteresisDb", "Hysteresis", 0., 24., 0.),
    C::db("rangeDb", "Range", -120., 0., -120.),
    C::hz("sidechainHpHz", "Detector Low Cut", 20., 4000., 20.),
    C::hz("sidechainLpHz", "Detector High Cut", 500., 20000., 20000.),
    C::choice("flip", "Mode", 1., 0.),
    C::choice("listen", "SC Listen", 1., 0.),
];

pub struct GatePlugin;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

impl Plugin for GatePlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        oxitone_graph::cached_descriptor(&DESCRIPTOR, || {
            descriptor(
                "oxitone.gate",
                BASE.into_iter().chain(EXTRA).map(C::spec).collect(),
                PluginCapabilities {
                    sidechain_input: true,
                    reports_tail: false,
                    ..Default::default()
                },
            )
        })
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(GateInstance::new(host.sample_rate))
    }
}

struct GateInstance {
    sample_rate: f64,
    threshold_db: f64,
    attack_ms: f64,
    hold_ms: f64,
    release_ms: f64,
    envelope: f32,
    gain: f32,
    hold_remaining: u32,
    extra: Controls<6>,
    open: bool,
    sc_hp: [BiquadF64; 2],
    sc_lp: [BiquadF64; 2],
    last_sc: [f64; 2],
    tick: u8,
}

impl GateInstance {
    fn new(sample_rate: f64) -> Self {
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
            threshold_db: -40.0,
            attack_ms: 1.0,
            hold_ms: 50.0,
            release_ms: 100.0,
            envelope: 0.0,
            gain: 0.0,
            hold_remaining: 0,
            extra: Controls::new(&EXTRA, sample_rate),
            open: false,
            sc_hp: [BiquadF64::new(hp_c), BiquadF64::new(hp_c)],
            sc_lp: [BiquadF64::new(lp_c), BiquadF64::new(lp_c)],
            last_sc: [20.0, 20000.0],
            tick: 0,
        }
    }

    fn set_parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        match id {
            "thresholdDb" => self.threshold_db = value.clamp(-80.0, 0.0),
            "attackMs" => self.attack_ms = value.clamp(0.01, 100.0),
            "holdMs" => self.hold_ms = value.clamp(0.0, 500.0),
            "releaseMs" => self.release_ms = value.clamp(1.0, 2000.0),
            _ => {}
        }
    }

    fn update_sc_filters(&mut self, hp_hz: f64, lp_hz: f64) {
        if (hp_hz - self.last_sc[0]).abs() > 1e-3 {
            let c = design(
                BiquadKind::Highpass,
                self.sample_rate,
                hp_hz.min(self.sample_rate * 0.45),
                std::f64::consts::FRAC_1_SQRT_2,
                0.,
            );
            for f in &mut self.sc_hp {
                f.set_coeffs(c);
            }
            self.last_sc[0] = hp_hz;
        }
        if (lp_hz - self.last_sc[1]).abs() > 1e-3 {
            let c = design(
                BiquadKind::Lowpass,
                self.sample_rate,
                lp_hz.min(self.sample_rate * 0.45),
                std::f64::consts::FRAC_1_SQRT_2,
                0.,
            );
            for f in &mut self.sc_lp {
                f.set_coeffs(c);
            }
            self.last_sc[1] = lp_hz;
        }
    }
}

impl PluginInstance for GateInstance {
    fn prepare(&mut self, sample_rate: f64, _max_block_size: u32) {
        self.sample_rate = sample_rate;
        self.extra.set_rate(sample_rate);
        self.last_sc = [-1.0; 2];
        self.update_sc_filters(self.extra.target[2], self.extra.target[3]);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        for event in ctx.parameter_events {
            self.set_parameter(event.parameter_id, event.value);
        }
        self.extra.events(ctx.parameter_events);
        crate::effects::pass_inputs(ctx);
        let frames = ctx.frames;
        let threshold = db_to_linear(self.threshold_db);
        let detector = ctx
            .sidechain
            .filter(|sc| sc.len() >= 2)
            .unwrap_or(ctx.inputs);
        let attack_step = 1.0 / (self.attack_ms / 1000.0 * self.sample_rate).max(1.0) as f32;
        let release_step = 1.0 / (self.release_ms / 1000.0 * self.sample_rate).max(1.0) as f32;
        let hold_frames = (self.hold_ms / 1000.0 * self.sample_rate) as u32;
        let env_coeff = (-1.0 / (0.005 * self.sample_rate)).exp() as f32;
        let (left, right) = ctx.outputs.split_at_mut(1);
        let left = &mut left[0][..frames];
        let right = &mut right[0][..frames];

        for n in 0..frames {
            let [hysteresis, range, sc_hp_hz, sc_lp_hz, flip_v, listen_v] = self.extra.next();
            if (self.tick & 15) == 0 {
                self.update_sc_filters(sc_hp_hz, sc_lp_hz);
            }
            self.tick = self.tick.wrapping_add(1);

            let use_hp = sc_hp_hz > 20.01;
            let use_lp = sc_lp_hz < 19999.0;
            let mut det_l = if detector[0][n].is_finite() {
                detector[0][n]
            } else {
                0.
            };
            let mut det_r = if detector[1][n].is_finite() {
                detector[1][n]
            } else {
                0.
            };
            if use_hp {
                det_l = self.sc_hp[0].next(det_l);
                det_r = self.sc_hp[1].next(det_r);
            } else {
                self.sc_hp[0].reset();
                self.sc_hp[1].reset();
            }
            if use_lp {
                det_l = self.sc_lp[0].next(det_l);
                det_r = self.sc_lp[1].next(det_r);
            } else {
                self.sc_lp[0].reset();
                self.sc_lp[1].reset();
            }

            let close_threshold = db_to_linear(self.threshold_db - hysteresis);
            let floor = if range <= -120. {
                0.
            } else {
                db_to_linear(range)
            };
            let raw_peak = det_l.abs().max(det_r.abs());
            let peak = if raw_peak.is_finite() { raw_peak } else { 0. };
            self.envelope = flush_denormal(peak.max(self.envelope * env_coeff));

            if self.envelope >= threshold {
                self.open = true;
            } else if self.envelope < close_threshold {
                self.open = false;
            }

            if flip_v >= 0.5 {
                if self.open {
                    self.hold_remaining = hold_frames;
                    self.gain = (self.gain - attack_step).max(floor);
                } else if self.hold_remaining > 0 {
                    self.hold_remaining -= 1;
                } else {
                    self.gain = (self.gain + release_step).min(1.0);
                }
            } else if self.open {
                self.hold_remaining = hold_frames;
                self.gain = (self.gain + attack_step).min(1.0);
            } else if self.hold_remaining > 0 {
                self.hold_remaining -= 1;
            } else {
                self.gain = (self.gain - release_step).max(floor);
            }

            if listen_v >= 0.5 {
                left[n] = det_l;
                right[n] = det_r;
            } else {
                left[n] *= self.gain;
                right[n] *= self.gain;
            }
        }
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
        self.hold_remaining = 0;
        self.open = false;
        self.extra.reset();
        self.gain = if self.extra.target[4] >= 0.5 {
            1.0
        } else {
            0.0
        };
        for f in &mut self.sc_hp {
            f.reset();
        }
        for f in &mut self.sc_lp {
            f.reset();
        }
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
