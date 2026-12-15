//! `oxitone.gate` — stereo-linked noise gate / ducker with attack, hold,
//! release, hysteresis, attenuation floor (`rangeDb`), filtered sidechain
//! detector (`sidechainHpHz`/`sidechainLpHz`), Duck flip mode, and sidechain
//! audition (`listen`). Zero latency.

mod descriptor;

use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_dsp::ftz::flush_denormal_f64;
use oxitone_graph::{HostContext, Plugin, PluginDescriptor, PluginInstance, ProcessContext};

use crate::effects::controls::Controls;
use crate::effects::db_to_linear;
use descriptor::{gate_descriptor, EXTRA};

pub struct GatePlugin;

impl Plugin for GatePlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        gate_descriptor()
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(GateInstance::new(host.sample_rate))
    }

    fn try_create_configured(
        &self,
        host: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = GateInstance::new(host.sample_rate);
        for (id, &val) in parameters {
            instance.set_parameter(id, val);
        }
        instance.extra.snap_map(parameters);
        instance.last_sc = [-1.0; 2];
        instance.update_sc_filters(instance.extra.target[2], instance.extra.target[3]);
        instance.reset();
        Ok(Box::new(instance))
    }
}

const CLOSED_FLOOR_DB: f64 = -96.0;

struct GateInstance {
    sample_rate: f64,
    threshold_db: f64,
    attack_ms: f64,
    hold_ms: f64,
    release_ms: f64,
    envelope: f64,
    gain_db: f64,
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
            gain_db: CLOSED_FLOOR_DB,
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
    fn initial_parameters_applied(&self) -> bool {
        true
    }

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
        let detector = ctx
            .sidechain
            .filter(|sc| sc.len() >= 2)
            .unwrap_or(ctx.inputs);
        let attack_frames = (self.attack_ms / 1000.0 * self.sample_rate).max(1.0);
        let release_frames = (self.release_ms / 1000.0 * self.sample_rate).max(1.0);
        let hold_frames = (self.hold_ms / 1000.0 * self.sample_rate) as u32;
        let env_coeff = (-1.0 / (0.005 * self.sample_rate)).exp();
        let (left, right) = ctx.outputs.split_at_mut(1);
        let left = &mut left[0][..frames];
        let right = &mut right[0][..frames];

        let thr_db = self.threshold_db;
        let threshold = f64::from(db_to_linear(thr_db));
        for n in 0..frames {
            let [hysteresis, range, sc_hp_hz, sc_lp_hz, flip_v, listen_v] = self.extra.next();
            if (self.tick & 15) == 0 {
                self.update_sc_filters(sc_hp_hz, sc_lp_hz);
            }
            self.tick = self.tick.wrapping_add(1);

            let hp_mix = ((sc_hp_hz - 20.0) / 2.0).clamp(0.0, 1.0) as f32;
            let lp_mix = ((20_000.0 - sc_lp_hz) / 500.0).clamp(0.0, 1.0) as f32;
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
            let hp_l = self.sc_hp[0].next(det_l);
            let hp_r = self.sc_hp[1].next(det_r);
            if hp_mix > 0.0 {
                det_l += (hp_l - det_l) * hp_mix;
                det_r += (hp_r - det_r) * hp_mix;
            }
            let lp_l = self.sc_lp[0].next(det_l);
            let lp_r = self.sc_lp[1].next(det_r);
            if lp_mix > 0.0 {
                det_l += (lp_l - det_l) * lp_mix;
                det_r += (lp_r - det_r) * lp_mix;
            }

            let close_threshold = f64::from(db_to_linear(thr_db - hysteresis));
            let floor_db = range.max(CLOSED_FLOOR_DB);
            let span_db = (-floor_db).max(1e-6);
            let attack_db_step = span_db / attack_frames;
            let release_db_step = span_db / release_frames;
            let floor_lin = if range <= -120. {
                0.0
            } else {
                db_to_linear(range)
            };
            let peak = f64::from(det_l.abs().max(det_r.abs()));
            self.envelope = flush_denormal_f64(peak.max(self.envelope * env_coeff));

            if self.envelope >= threshold {
                self.open = true;
            } else if self.envelope < close_threshold {
                self.open = false;
            }

            self.gain_db = self.gain_db.clamp(floor_db, 0.0);
            if flip_v >= 0.5 {
                if self.open {
                    self.hold_remaining = hold_frames;
                    self.gain_db = (self.gain_db - attack_db_step).max(floor_db);
                } else if self.hold_remaining > 0 {
                    self.hold_remaining -= 1;
                } else {
                    self.gain_db = (self.gain_db + release_db_step).min(0.0);
                }
            } else if self.open {
                self.hold_remaining = hold_frames;
                self.gain_db = (self.gain_db + attack_db_step).min(0.0);
            } else if self.hold_remaining > 0 {
                self.hold_remaining -= 1;
            } else {
                self.gain_db = (self.gain_db - release_db_step).max(floor_db);
            }

            let gain = if self.gain_db >= 0.0 {
                1.0
            } else if self.gain_db <= floor_db {
                floor_lin
            } else {
                db_to_linear(self.gain_db)
            };

            if listen_v >= 0.5 {
                left[n] = det_l;
                right[n] = det_r;
            } else {
                left[n] *= gain;
                right[n] *= gain;
            }
        }
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
        self.hold_remaining = 0;
        self.open = false;
        self.extra.reset();
        let floor_db = self.extra.target[1].max(CLOSED_FLOOR_DB);
        self.gain_db = if self.extra.target[4] >= 0.5 {
            0.0
        } else {
            floor_db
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
