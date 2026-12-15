//! Smoothed filtering, stereo width and input-driven wet ducking for spatial effects.
use super::wet_tone::WetTone;
use crate::effects::controls::{Control as C, Controls};
use oxitone_graph::ProcessContext;
const TABLE: [C; 4] = [
    C::hz("highpassHz", "Wet Highpass", 20., 2000., 20.),
    C::hz("lowpassHz", "Wet Lowpass", 1000., 20000., 20000.),
    C::linear("ducking", "Wet Ducking", 0., 1., 0.),
    C::linear("width", "Width", 0., 2., 1.),
];
pub(crate) fn specs() -> impl Iterator<Item = oxitone_core::wire::ParameterSpec> {
    TABLE.into_iter().map(C::spec)
}
pub(crate) struct WetShape {
    rate: f64,
    controls: Controls<4>,
    tone: WetTone,
    first: bool,
    envelope: f64,
}
impl WetShape {
    pub fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            tone: WetTone::default(),
            first: true,
            envelope: 0.,
        }
    }
    pub fn snap_map(&mut self, params: &std::collections::BTreeMap<String, f64>) {
        self.controls.snap_map(params);
    }
    pub fn set_rate(&mut self, rate: f64) {
        self.rate = rate;
        self.controls.set_rate(rate);
        self.reset();
    }
    pub fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        if self.first && ctx.frames > 0 {
            self.controls.reset();
            self.first = false;
        }
        let attack = (-1. / (0.005 * self.rate)).exp();
        let release = (-1. / (0.15 * self.rate)).exp();
        for n in 0..ctx.frames {
            let v = self.controls.next();
            let raw_peak = ctx.inputs[0][n].abs().max(ctx.inputs[1][n].abs()) as f64;
            let peak = if raw_peak.is_finite() { raw_peak } else { 0. };
            self.envelope = peak
                + (self.envelope - peak)
                    * if peak > self.envelope {
                        attack
                    } else {
                        release
                    };
            if self.envelope < 1e-20 {
                self.envelope = 0.;
            }
            self.tone.tune(self.rate, v[0], v[1]);
            let wet = [
                self.tone.next(0, ctx.outputs[0][n]) as f64,
                self.tone.next(1, ctx.outputs[1][n]) as f64,
            ];
            let gain = 1. / (1. + self.envelope * v[2] * 12.);
            let mid = (wet[0] + wet[1]) * 0.5;
            let side = (wet[0] - wet[1]) * 0.5 * v[3];
            ctx.outputs[0][n] = ((mid + side) * gain) as f32;
            ctx.outputs[1][n] = ((mid - side) * gain) as f32;
        }
    }
    pub fn reset(&mut self) {
        self.controls.reset();
        self.tone = WetTone::default();
        self.first = true;
        self.envelope = 0.;
    }
}
