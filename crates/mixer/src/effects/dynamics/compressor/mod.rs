//! `oxitone.compressor` — stereo-linked RMS/peak compressor with soft knee
//! and makeup gain. Declares `sidechain_input`: the detector reads the
//! sidechain buses when the host provides them, otherwise the main input.
//! Zero latency; gain reduction is attack/release smoothed per sample.

mod descriptor;

use oxitone_dsp::ftz::flush_denormal_f64;
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_graph::{HostContext, Plugin, PluginDescriptor, PluginInstance, ProcessContext};

use crate::effects::{db_to_linear, lfo_duck::LfoDucker};
use descriptor::compressor_descriptor;

pub struct CompressorPlugin;

impl Plugin for CompressorPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        compressor_descriptor()
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(CompressorInstance::new(host.sample_rate))
    }

    fn try_create_configured(
        &self,
        host: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = CompressorInstance::new(host.sample_rate);
        for (id, &val) in parameters {
            instance.set_parameter(id, val);
        }
        instance.lfo.snap_map(parameters);
        instance.reset();
        Ok(Box::new(instance))
    }
}

struct CompressorInstance {
    sample_rate: f64,
    threshold_db: f64,
    ratio: f64,
    attack_ms: f64,
    release_ms: f64,
    knee_db: f64,
    makeup_db: f64,
    rms_detector: bool,
    threshold_smooth: OnePoleSmoother,
    ratio_smooth: OnePoleSmoother,
    knee_smooth: OnePoleSmoother,
    makeup_smooth: OnePoleSmoother,
    envelope: f64,
    mean_square: f64,
    gain_db: f64,
    detector_hz: OnePoleSmoother,
    detector_target: f32,
    detector_low: [f64; 2],
    lfo: LfoDucker,
}

impl CompressorInstance {
    fn new(sample_rate: f64) -> Self {
        let mut threshold_smooth = OnePoleSmoother::new(sample_rate, 5.0);
        threshold_smooth.snap(-18.0);
        let mut ratio_smooth = OnePoleSmoother::new(sample_rate, 5.0);
        ratio_smooth.snap(4.0);
        let mut knee_smooth = OnePoleSmoother::new(sample_rate, 5.0);
        knee_smooth.snap(6.0);
        let mut makeup_smooth = OnePoleSmoother::new(sample_rate, 20.0);
        makeup_smooth.snap(1.0);
        let mut detector_hz = OnePoleSmoother::new(sample_rate, 5.);
        detector_hz.snap(20.);
        Self {
            sample_rate,
            threshold_db: -18.0,
            ratio: 4.0,
            attack_ms: 10.0,
            release_ms: 150.0,
            knee_db: 6.0,
            makeup_db: 0.0,
            rms_detector: false,
            threshold_smooth,
            ratio_smooth,
            knee_smooth,
            makeup_smooth,
            envelope: 0.0,
            mean_square: 0.0,
            gain_db: 0.0,
            detector_hz,
            detector_target: 20.,
            detector_low: [0.; 2],
            lfo: LfoDucker::new(sample_rate),
        }
    }

    fn set_parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        match id {
            "thresholdDb" => {
                self.threshold_db = value.clamp(-60.0, 0.0);
                self.threshold_smooth.set_target(self.threshold_db as f32);
            }
            "ratio" => {
                self.ratio = value.clamp(1.0, 40.0);
                self.ratio_smooth.set_target(self.ratio as f32);
            }
            "attackMs" => self.attack_ms = value.clamp(0.1, 200.0),
            "releaseMs" => self.release_ms = value.clamp(10.0, 2000.0),
            "kneeDb" => {
                self.knee_db = value.clamp(0.0, 24.0);
                self.knee_smooth.set_target(self.knee_db as f32);
            }
            "makeupDb" => {
                self.makeup_db = value.clamp(0.0, 24.0);
                self.makeup_smooth.set_target(db_to_linear(self.makeup_db));
            }
            "detector" => self.rms_detector = value.round() >= 1.0,
            "sidechainHighpassHz" => {
                self.detector_target = value.clamp(20., 2000.) as f32;
                self.detector_hz.set_target(self.detector_target);
            }
            _ => {}
        }
    }

    #[inline]
    fn gain_db_curve(level_db: f64, threshold_db: f64, ratio: f64, knee: f64) -> f64 {
        let over = level_db - threshold_db;
        if knee > 0.0 && over.abs() <= knee / 2.0 {
            (1.0 / ratio - 1.0) * (over + knee / 2.0).powi(2) / (2.0 * knee)
        } else if over > 0.0 {
            over * (1.0 / ratio - 1.0)
        } else {
            0.0
        }
    }
}

impl PluginInstance for CompressorInstance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, sample_rate: f64, _max_block_size: u32) {
        self.sample_rate = sample_rate;
        self.threshold_smooth = OnePoleSmoother::new(sample_rate, 5.0);
        self.ratio_smooth = OnePoleSmoother::new(sample_rate, 5.0);
        self.knee_smooth = OnePoleSmoother::new(sample_rate, 5.0);
        self.makeup_smooth = OnePoleSmoother::new(sample_rate, 20.0);
        self.detector_hz = OnePoleSmoother::new(sample_rate, 5.);
        self.lfo.set_rate_with_preroll(sample_rate, 0);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.lfo.events(ctx.parameter_events);
        self.lfo
            .set_block_beat(ctx.transport.and_then(|t| t.beat_lock_window()), ctx.frames);
        for event in ctx.parameter_events {
            self.set_parameter(event.parameter_id, event.value);
        }
        crate::effects::pass_inputs(ctx);
        let frames = ctx.frames;
        let (det_l, det_r): (&[f32], &[f32]) = match ctx.sidechain {
            Some(sc) if sc.len() >= 2 => (&sc[0][..frames], &sc[1][..frames]),
            _ => (&ctx.inputs[0][..frames], &ctx.inputs[1][..frames]),
        };
        let attack_coeff = (-1.0 / (self.attack_ms / 1000.0 * self.sample_rate)).exp();
        let release_coeff = (-1.0 / (self.release_ms / 1000.0 * self.sample_rate)).exp();
        let rms_coeff = (-1.0 / (0.050 * self.sample_rate)).exp();
        let (left, right) = ctx.outputs.split_at_mut(1);
        let left = &mut left[0][..frames];
        let right = &mut right[0][..frames];
        let lfo_idle = self.lfo.try_skip_idle(frames);
        let det_settled = self.detector_hz.is_settled();
        let curve_settled = self.threshold_smooth.is_settled()
            && self.ratio_smooth.is_settled()
            && self.knee_smooth.is_settled();
        let makeup_settled = self.makeup_smooth.is_settled();
        let mut hz = self.detector_hz.value() as f64;
        let mut coefficient = if det_settled && hz > 20.0001 {
            1. - (-std::f64::consts::TAU * hz / self.sample_rate).exp()
        } else {
            if det_settled {
                self.detector_low = [0.; 2];
            }
            0.0
        };
        let (mut thr, mut rat, mut knee) = (
            f64::from(self.threshold_smooth.value()),
            f64::from(self.ratio_smooth.value()),
            f64::from(self.knee_smooth.value()),
        );
        let makeup_const = self.makeup_smooth.value();
        for n in 0..frames {
            if !det_settled {
                hz = self.detector_hz.next_sample() as f64;
                if hz > 20.0001 {
                    coefficient = 1. - (-std::f64::consts::TAU * hz / self.sample_rate).exp();
                } else {
                    self.detector_low = [0.; 2];
                }
            }
            if !curve_settled {
                thr = f64::from(self.threshold_smooth.next_sample());
                rat = f64::from(self.ratio_smooth.next_sample());
                knee = f64::from(self.knee_smooth.next_sample());
            }
            let linked = if hz <= 20.0001 {
                let l = if det_l[n].is_finite() {
                    f64::from(det_l[n].abs())
                } else {
                    0.
                };
                let r = if det_r[n].is_finite() {
                    f64::from(det_r[n].abs())
                } else {
                    0.
                };
                l.max(r)
            } else {
                let mut peak = 0f64;
                for (ch, input) in [det_l[n], det_r[n]].into_iter().enumerate() {
                    let clean = if input.is_finite() { input as f64 } else { 0. };
                    self.detector_low[ch] = flush_denormal_f64(
                        self.detector_low[ch] + coefficient * (clean - self.detector_low[ch]),
                    );
                    peak = peak.max((clean - self.detector_low[ch]).abs());
                }
                peak
            };
            let level_db = if self.rms_detector {
                let sq = (linked * linked).min(1e30);
                self.mean_square = flush_denormal_f64(
                    self.mean_square + (sq - self.mean_square) * (1.0 - rms_coeff),
                );
                10.0 * self.mean_square.max(1e-24).log10()
            } else {
                self.envelope = flush_denormal_f64(linked.max(self.envelope * release_coeff));
                20.0 * self.envelope.max(1e-12).log10()
            };
            let target_db = Self::gain_db_curve(level_db, thr, rat, knee);
            let coeff = if target_db < self.gain_db {
                attack_coeff
            } else {
                release_coeff
            };
            self.gain_db += (target_db - self.gain_db) * (1.0 - coeff);
            if (target_db - self.gain_db).abs() < 1e-12 {
                self.gain_db = target_db;
            }
            let comp_gain = if self.gain_db == 0.0 {
                1.0
            } else {
                db_to_linear(self.gain_db)
            };
            let makeup = if makeup_settled {
                makeup_const
            } else {
                self.makeup_smooth.next_sample()
            };
            let lfo_gain = if lfo_idle { 1.0 } else { self.lfo.next() };
            let gain = comp_gain * makeup * lfo_gain;
            left[n] *= gain;
            right[n] *= gain;
        }
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
        self.mean_square = 0.0;
        self.gain_db = 0.0;
        self.threshold_smooth.snap(self.threshold_db as f32);
        self.ratio_smooth.snap(self.ratio as f32);
        self.knee_smooth.snap(self.knee_db as f32);
        self.makeup_smooth.snap(db_to_linear(self.makeup_db));
        self.detector_low = [0.; 2];
        self.detector_hz.snap(self.detector_target);
        self.lfo.reset();
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
