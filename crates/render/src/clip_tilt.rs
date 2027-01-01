//! Per-clip smoothed stereo tilt shelf filter (`tone` in `-1..=1`, ±6 dB at 1 kHz).

use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_dsp::gain_pan::OnePoleSmoother;

const TILT_HZ: f64 = 1000.0;
const TILT_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;
const TILT_MAX_DB: f64 = 6.0;

fn tilt_coeffs(sample_rate: f64, tone: f32) -> [[BiquadF64; 2]; 2] {
    let gain = f64::from(tone) * TILT_MAX_DB;
    let make = |kind, g| BiquadF64::new(design(kind, sample_rate, TILT_HZ, TILT_Q, g));
    [
        [
            make(BiquadKind::LowShelf, -gain),
            make(BiquadKind::HighShelf, gain),
        ],
        [
            make(BiquadKind::LowShelf, -gain),
            make(BiquadKind::HighShelf, gain),
        ],
    ]
}

pub(crate) struct ClipTilt {
    stages: [[BiquadF64; 2]; 2],
    current_tone: f32,
    dirty: bool,
}

impl ClipTilt {
    pub(crate) fn new(sample_rate: f64, initial_tone: f32) -> Self {
        Self {
            stages: tilt_coeffs(sample_rate, initial_tone),
            current_tone: initial_tone,
            dirty: initial_tone.abs() >= 1e-6,
        }
    }

    pub(crate) fn reset(&mut self, sample_rate: f64, initial_tone: f32) {
        self.stages = tilt_coeffs(sample_rate, initial_tone);
        self.current_tone = initial_tone;
        self.dirty = initial_tone.abs() >= 1e-6;
    }

    pub(crate) fn process(
        &mut self,
        tone: &mut OnePoleSmoother,
        sample_rate: f64,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        if tone.is_settled() {
            let target = tone.value();
            if (target - self.current_tone).abs() > 1e-6 {
                self.retarget(sample_rate, target);
            }
            if self.current_tone.abs() < 1e-6 && !self.dirty {
                return;
            }
            self.stages[0][0].process(out_l);
            self.stages[0][1].process(out_l);
            self.stages[1][0].process(out_r);
            self.stages[1][1].process(out_r);
            if self.current_tone.abs() < 1e-6
                && out_l.iter().chain(out_r.iter()).all(|v| v.abs() < 1e-9)
            {
                for ch in &mut self.stages {
                    ch[0].reset();
                    ch[1].reset();
                }
                self.dirty = false;
            } else if self.current_tone.abs() >= 1e-6 {
                self.dirty = true;
            }
            return;
        }

        self.dirty = true;
        let frames = out_l.len().min(out_r.len());
        let mut offset = 0;
        while offset < frames {
            let chunk = (frames - offset).min(16);
            let mut val = tone.value();
            for _ in 0..chunk {
                val = tone.next_sample();
            }
            if (val - self.current_tone).abs() > 1e-6 {
                self.retarget(sample_rate, val);
            }
            let sl = &mut out_l[offset..offset + chunk];
            let sr_out = &mut out_r[offset..offset + chunk];
            self.stages[0][0].process(sl);
            self.stages[0][1].process(sl);
            self.stages[1][0].process(sr_out);
            self.stages[1][1].process(sr_out);
            offset += chunk;
        }
    }

    fn retarget(&mut self, sample_rate: f64, val: f32) {
        let gain = f64::from(val) * TILT_MAX_DB;
        let lo = design(BiquadKind::LowShelf, sample_rate, TILT_HZ, TILT_Q, -gain);
        let hi = design(BiquadKind::HighShelf, sample_rate, TILT_HZ, TILT_Q, gain);
        for ch in &mut self.stages {
            ch[0].set_coeffs(lo);
            ch[1].set_coeffs(hi);
        }
        self.current_tone = val;
    }
}
