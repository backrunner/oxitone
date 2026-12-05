//! Tempo-synced / free stereo auto-pan and tremolo with bass bypass protection.
use super::controls::{Control as C, Controls};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 7] = [
    C::beats("rateBeats", "Rate (beats)", 0.0625, 16., 1.),
    C::seconds("rateSeconds", "Rate (seconds)", 0.02, 10., 0.5),
    C::linear("depth", "Depth", 0., 1., 0.65),
    C::linear("stereoPhase", "Stereo Phase", 0., 1., 0.5),
    C::choice("shape", "Wave Shape", 3., 0.),
    C::hz("bassBypassHz", "Bass Bypass", 20., 500., 120.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub struct AutoPanPlugin;
impl Plugin for AutoPanPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        D.get_or_init(|| {
            super::descriptor(
                "oxitone.auto-pan",
                TABLE.map(C::spec).to_vec(),
                PluginCapabilities::default(),
            )
        })
    }
    fn create(&self, h: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(h.sample_rate))
    }
}

struct Instance {
    rate: f64,
    controls: Controls<7>,
    phase: f64,
    mod_gain: [f64; 2],
    low: [f64; 2],
    transport_beat: Option<(f64, f64, f64)>,
}

impl Instance {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            phase: 0.,
            mod_gain: [1.; 2],
            low: [0.; 2],
            transport_beat: None,
        }
    }
}

impl PluginInstance for Instance {
    fn prepare(&mut self, rate: f64, _: u32) {
        self.rate = rate;
        self.controls.set_rate(rate);
        self.reset();
    }
    fn set_transport_beat(&mut self, beats: Option<(f64, f64, f64)>) {
        self.transport_beat = beats;
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        let smooth_c = 1. - (-1. / (0.0015 * self.rate)).exp();
        let beat_step = self
            .transport_beat
            .filter(|&(_, _, rb)| rb > 0.0 && ctx.frames > 0)
            .map(|(s, e, rb)| (s, (e - s) / ctx.frames as f64, rb));
        for n in 0..ctx.frames {
            if let Some((beat_start, per_frame, rate_beats)) = beat_step {
                self.phase = ((beat_start + n as f64 * per_frame) / rate_beats).rem_euclid(1.0);
            }
            let v = self.controls.next();
            let lp_c = 1. - (-std::f64::consts::TAU * v[5] / self.rate).exp();
            let out_g = super::db_to_linear(v[6]);
            let shape = v[4].round() as u8;
            for ch in 0..2 {
                let p = (self.phase + ch as f64 * v[3]).fract();
                let wave = match shape {
                    1 => 1. - (2. * p - 1.).abs(),
                    2 => 1. - p,
                    3 => {
                        if p < 0.5 {
                            1.
                        } else {
                            0.
                        }
                    }
                    _ => 0.5 + 0.5 * (std::f64::consts::TAU * p).sin(),
                };
                let target_mod = 1. - v[2] * (1. - wave);
                self.mod_gain[ch] += (target_mod - self.mod_gain[ch]) * smooth_c;
                if (target_mod - self.mod_gain[ch]).abs() < 1e-12 {
                    self.mod_gain[ch] = target_mod;
                }
                let x = ctx.inputs[ch][n] as f64;
                self.low[ch] += lp_c * (x - self.low[ch]);
                if self.low[ch].abs() < 1e-20 {
                    self.low[ch] = 0.;
                }
                let y = if v[5] <= 20.0001 {
                    x * self.mod_gain[ch]
                } else {
                    self.low[ch] + (x - self.low[ch]) * self.mod_gain[ch]
                };
                ctx.outputs[ch][n] = y as f32 * out_g;
            }
            if beat_step.is_none() {
                self.phase = (self.phase + 1. / (v[1].max(0.02) * self.rate)) % 1.0;
            }
        }
    }
    fn reset(&mut self) {
        self.controls.reset();
        self.phase = 0.;
        self.mod_gain = [1.; 2];
        self.low = [0.; 2];
    }
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
