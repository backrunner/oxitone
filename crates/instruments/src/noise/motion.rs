//! Per-note beat sweep and independent, smoothly interpolated random modulation.
use oxitone_graph::TransportInfo;

use super::{color::Prng32, params as p};

/// Shared by the Rust voice and the source preview. Frequency is logarithmic.
#[derive(Clone, Copy)]
pub struct Sweep {
    target_hz: f64,
    bend: f64,
    fade: f64,
}

impl Sweep {
    pub fn new(target_hz: f64, curve: f64, fade: f64) -> Self {
        Self {
            target_hz,
            bend: (3. * curve.clamp(-1., 1.)).exp2(),
            fade,
        }
    }

    fn shape(self, t: f64) -> f64 {
        let t = t.clamp(0., 1.);
        if t <= 0. || t >= 1. {
            return t;
        }
        t / (t + (1. - t) * self.bend)
    }

    pub fn cutoff(self, start_hz: f64, t: f64) -> f64 {
        start_hz * (self.target_hz / start_hz).powf(self.shape(t))
    }

    pub fn gain(self, t: f64) -> f64 {
        1. - self.fade.max(0.) + self.fade * self.shape(t)
    }
}

pub(super) fn beats_per_frame(info: Option<TransportInfo>, frames: usize, rate: f64) -> f64 {
    if let Some(t) = info {
        let span = t.block_end_beat - t.block_start_beat;
        if !t.tempo_is_constant && frames > 0 && span.is_finite() && span > 0. {
            return span / frames as f64;
        }
        if t.bpm.is_finite() && t.bpm > 0. {
            return t.bpm / (60. * rate);
        }
    }
    2. / rate
}

#[derive(Clone, Copy)]
pub(super) struct MotionParams {
    sweep: Option<Sweep>,
    step: f64,
    drift_step: f64,
    depths: [f64; 3],
}

impl MotionParams {
    pub fn new(values: &[f64], beats_per_frame: f64, sample_rate: f64) -> Self {
        Self {
            sweep: (values[p::SWEEP_ENABLED] > 0.).then(|| {
                Sweep::new(
                    values[p::SWEEP_TO],
                    values[p::SWEEP_CURVE],
                    values[p::SWEEP_FADE],
                )
            }),
            step: beats_per_frame / values[p::SWEEP_BEATS],
            drift_step: values[p::DRIFT_RATE] / sample_rate,
            depths: [
                values[p::DRIFT_CUTOFF],
                values[p::DRIFT_LEVEL],
                values[p::DRIFT_PAN],
            ],
        }
    }
}

/// Unrelated speeds keep the cutoff, level and pan lanes from lining up.
const DRIFT_RATES: [f64; 3] = [1., 1.61, 0.73];

struct Drift {
    rng: Prng32,
    phase: f64,
    start: f64,
    end: f64,
}

impl Drift {
    fn new(seed: u32) -> Self {
        let mut rng = Prng32::from_seed(seed);
        Self {
            phase: 0.,
            start: rng.next_bipolar(),
            end: rng.next_bipolar(),
            rng,
        }
    }

    /// Value once the phase has moved on by `step`, at most to the next random point.
    fn value_after(&self, step: f64) -> f64 {
        let t = (self.phase + step).min(1.);
        self.start + (self.end - self.start) * (t * t * (3. - 2. * t))
    }

    fn advance(&mut self, step: f64) {
        self.phase += step;
        // At most 32 frames at 4 Hz * 1.61, even at the minimum sample rate.
        if self.phase >= 1. {
            self.phase -= 1.;
            self.start = self.end;
            self.end = self.rng.next_bipolar();
        }
    }
}

pub(super) struct Motion {
    progress: f64,
    lanes: [Drift; 3],
}

impl Motion {
    pub fn new(seed: u32) -> Self {
        Self {
            progress: 0.,
            lanes: [0xAF12_3D41, 0xAB28_20BA, 0xE179_DB07].map(|salt| Drift::new(seed ^ salt)),
        }
    }

    /// Sweep cutoff `ahead` frames from now.
    pub fn cutoff(&self, params: MotionParams, base_hz: f64, ahead: usize) -> f64 {
        let progress = self.progress + params.step * ahead as f64;
        params
            .sweep
            .map_or(base_hz, |s| s.cutoff(base_hz, progress))
    }

    pub fn control_frames(&self, params: MotionParams) -> usize {
        let max = super::voice::CONTROL_CHUNK;
        if params.sweep.is_some() && self.progress < 1. {
            // Increase resolution for short sweeps, up to audio rate.
            return ((1. / (1024. * params.step)) as usize).clamp(1, max);
        }
        max
    }

    #[inline]
    pub fn next_gain(&mut self, params: MotionParams) -> f32 {
        let Some(sweep) = params.sweep else { return 1. };
        let gain = sweep.gain(self.progress);
        self.progress = (self.progress + params.step).min(1.);
        gain as f32
    }

    /// Random cutoff, level and pan offsets `ahead` frames from now.
    pub fn drift(&self, params: MotionParams, ahead: usize) -> [f64; 3] {
        let step = params.drift_step * ahead as f64;
        std::array::from_fn(|i| self.lanes[i].value_after(step * DRIFT_RATES[i]) * params.depths[i])
    }

    pub fn advance_drift(&mut self, params: MotionParams, frames: usize) {
        let step = params.drift_step * frames as f64;
        for (lane, rate) in self.lanes.iter_mut().zip(DRIFT_RATES) {
            lane.advance(step * rate);
        }
    }
}
