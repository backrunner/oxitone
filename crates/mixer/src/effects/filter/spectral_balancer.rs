//! 8-band adaptive spectral envelope balancer & resonance suppressor.
use crate::effects::controls::{Control as C, Controls};
use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const BANDS: usize = 8;
const FREQS: [f64; BANDS] = [63., 160., 400., 1000., 2500., 5500., 10000., 16000.];
const Q: f64 = 1.4;

const TABLE: [C; 9] = [
    C::linear("amount", "Amount", 0., 1., 0.4),
    C::choice("profile", "Target Profile", 2., 0.),
    C::choice("mode", "Action", 1., 0.),
    C::db("crestDb", "Sensitivity", 0., 18., 6.),
    C::linear("speed", "Speed", 0., 1., 0.5),
    C::hz("focusLowHz", "Low Bound", 20., 1000., 80.),
    C::hz("focusHighHz", "High Bound", 2000., 20000., 14000.),
    C::choice("delta", "Delta Listen", 1., 0.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub struct SpectralBalancerPlugin;
impl Plugin for SpectralBalancerPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.spectral-balancer",
            &TABLE,
            PluginCapabilities::default(),
        )
    }
    fn create(&self, h: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(h.sample_rate))
    }
    fn try_create_configured(
        &self,
        h: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = Instance::new(h.sample_rate);
        instance.controls.snap_map(parameters);
        Ok(Box::new(instance))
    }
}

struct Instance {
    rate: f64,
    controls: Controls<9>,
    det: [[BiquadF64; 2]; BANDS],
    audio: [[BiquadF64; 2]; BANDS],
    env: [f64; BANDS],
    gain_db: [f64; BANDS],
    tick: u8,
}

impl Instance {
    fn new(rate: f64) -> Self {
        let unity = design(BiquadKind::Peak, rate, 1000., Q, 0.);
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            det: std::array::from_fn(|b| {
                let c = design(BiquadKind::Bandpass, rate, FREQS[b], Q, 0.);
                [BiquadF64::new(c), BiquadF64::new(c)]
            }),
            audio: std::array::from_fn(|_| [BiquadF64::new(unity), BiquadF64::new(unity)]),
            env: [0.; BANDS],
            gain_db: [0.; BANDS],
            tick: 0,
        }
    }

    fn update_gains(&mut self, v: &[f64; 9]) {
        // Constant-Q bandpass detectors measure pink noise (-3 dB/oct PSD) flat (0 dB/oct),
        // so Neutral/Warm/Bright slopes are expressed relative to pink noise.
        let slope = [0.0, -1.2, 1.0][(v[1].round() as usize).min(2)];
        let balance = v[2] >= 0.5;
        let crest = v[3];
        let amount = v[0];
        let focus_low = v[5].min(v[6] * 0.8);
        let focus_high = v[6];
        let mut tilted = [0.0f64; BANDS];
        let mut weights = [0.0f64; BANDS];
        let mut peak_tilted = -120.0f64;
        let mut peak_raw = -120.0f64;
        for b in 0..BANDS {
            let hz = FREQS[b];
            if hz >= self.rate * 0.45 {
                continue;
            }
            let w_low = if hz >= focus_low {
                1.
            } else {
                (hz / focus_low).powi(4)
            };
            let w_high = if hz <= focus_high {
                1.
            } else {
                (focus_high / hz).powi(4)
            };
            weights[b] = (w_low * w_high).clamp(0., 1.);
            let band_db = 20. * self.env[b].max(1e-12).log10();
            tilted[b] = band_db - slope * (hz / 1000.).log2();
            if weights[b] > 0.2 {
                peak_tilted = peak_tilted.max(tilted[b]);
                peak_raw = peak_raw.max(band_db);
            }
        }
        let mut sum = 0.0f64;
        let mut w_sum = 0.0f64;
        for b in 0..BANDS {
            if weights[b] > 0.05 {
                let clamped = tilted[b].max(peak_tilted - 30.);
                sum += clamped * weights[b];
                w_sum += weights[b];
            }
        }
        let avg_db = if w_sum > 0. { sum / w_sum } else { -120. };
        let silent = peak_raw < -78.;
        let smooth_48k = 0.02 + 0.14 * v[4];
        let smooth = 1. - (1. - smooth_48k).powf(48_000. / self.rate.max(1.));
        for b in 0..BANDS {
            let target = if silent || weights[b] <= 1e-4 {
                0.
            } else {
                let diff = tilted[b] - avg_db;
                let raw = if diff > crest {
                    -((diff - crest) * amount).min(12.)
                } else if balance && diff < -crest && tilted[b] > -72. {
                    ((-crest - diff) * 0.5 * amount).min(6.)
                } else {
                    0.
                };
                raw * weights[b]
            };
            self.gain_db[b] += (target - self.gain_db[b]) * smooth;
            if self.gain_db[b].abs() < 1e-4 && target == 0. {
                self.gain_db[b] = 0.;
            }
            let c = design(BiquadKind::Peak, self.rate, FREQS[b], Q, self.gain_db[b]);
            self.audio[b][0].set_coeffs(c);
            self.audio[b][1].set_coeffs(c);
        }
    }
}

impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }
    fn prepare(&mut self, rate: f64, _: u32) {
        self.rate = rate;
        self.controls.set_rate(rate);
        for b in 0..BANDS {
            let dc = design(BiquadKind::Bandpass, rate, FREQS[b], Q, 0.);
            self.det[b] = [BiquadF64::new(dc), BiquadF64::new(dc)];
        }
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        for n in 0..ctx.frames {
            let v = self.controls.next();
            let atk_ms = 35. - v[4] * 30.;
            let rel_ms = 320. - v[4] * 260.;
            let atk_c = (-1. / (atk_ms * 0.001 * self.rate)).exp();
            let rel_c = (-1. / (rel_ms * 0.001 * self.rate)).exp();
            let dry_l = if ctx.inputs[0][n].is_finite() {
                ctx.inputs[0][n]
            } else {
                0.
            };
            let dry_r = if ctx.inputs[1][n].is_finite() {
                ctx.inputs[1][n]
            } else {
                0.
            };
            let mut l = dry_l;
            let mut r = dry_r;
            for b in 0..BANDS {
                let d0 = self.det[b][0].next(dry_l).abs() as f64;
                let d1 = self.det[b][1].next(dry_r).abs() as f64;
                let raw_peak = d0.max(d1);
                let peak = if raw_peak.is_finite() { raw_peak } else { 0. };
                self.env[b] =
                    peak + (self.env[b] - peak) * if peak > self.env[b] { atk_c } else { rel_c };
                if !self.env[b].is_finite() || self.env[b] < 1e-20 {
                    self.env[b] = 0.;
                }
            }
            if self.tick == 0 {
                self.update_gains(&v);
            }
            self.tick = (self.tick + 1) & 15;
            for b in 0..BANDS {
                l = self.audio[b][0].next(l);
                r = self.audio[b][1].next(r);
            }
            let out_gain = crate::effects::db_to_linear(v[8]);
            if v[7] >= 0.5 {
                ctx.outputs[0][n] = (l - dry_l) * out_gain;
                ctx.outputs[1][n] = (r - dry_r) * out_gain;
            } else {
                ctx.outputs[0][n] = l * out_gain;
                ctx.outputs[1][n] = r * out_gain;
            }
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        for pair in self.det.iter_mut().chain(&mut self.audio) {
            pair[0].reset();
            pair[1].reset();
        }
        let unity = design(BiquadKind::Peak, self.rate, 1000., Q, 0.);
        for pair in &mut self.audio {
            pair[0].set_coeffs(unity);
            pair[1].set_coeffs(unity);
        }
        self.env = [0.; BANDS];
        self.gain_db = [0.; BANDS];
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
