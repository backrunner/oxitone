//! `oxitone.pitch-shifter` — duration-preserving pitch/frequency processor
//! supporting musical transposition (`Pitch`: semitones + cents), harmonic
//! Hz-to-Hz tuning (`Tune Hz`: `sourceHz` → `targetHz`), and latency-aligned
//! linear frequency shifting (`Shift Hz`: additive ±Hz via 257-tap Hilbert
//! SSB). Constant latency (`window / 2 + 8` frames) across all modes.

use std::sync::OnceLock;

use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use crate::effects::{
    controls::{Control as C, Controls},
    fractional::FractionalDelay,
};

const TAPS: usize = 257;
const HILBERT_DELAY: usize = 128;

const TABLE: [C; 7] = [
    C::linear("semitones", "Semitones", -24., 24., 7.),
    C::linear("cents", "Fine", -100., 100., 0.),
    C::db("outputDb", "Output", -24., 12., 0.),
    C::choice("mode", "Mode", 2., 0.),
    C::hz("sourceHz", "Source Hz", 20., 4000., 440.),
    C::hz("targetHz", "Target Hz", 20., 4000., 440.),
    C::bipolar("shiftHz", "Shift Hz", -2000., 2000., 0.),
];

pub struct PitchShifterPlugin;

impl Plugin for PitchShifterPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.pitch-shifter",
            &TABLE,
            PluginCapabilities {
                reports_tail: true,
                sidechain_input: false,
                ..Default::default()
            },
        )
    }

    fn create(&self, h: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(h.sample_rate))
    }
}

fn hilbert_taps() -> [f64; TAPS] {
    std::array::from_fn(|i| {
        let n = i as i32 - HILBERT_DELAY as i32;
        if n % 2 == 0 {
            return 0.;
        }
        let angle = std::f64::consts::TAU * i as f64 / (TAPS - 1) as f64;
        2. / (std::f64::consts::PI * n as f64)
            * (0.42 - 0.5 * angle.cos() + 0.08 * (2. * angle).cos())
    })
}

struct Instance {
    rate: f64,
    controls: Controls<7>,
    lines: [FractionalDelay; 2],
    raw_lines: [FractionalDelay; 2],
    taps: [f64; TAPS],
    hilbert_hist: [[f32; TAPS]; 2],
    hilbert_pos: usize,
    ssb_phase: f64,
    phase: f64,
    window: usize,
    tail: u64,
    low: [[f64; 2]; 2],
}

impl Instance {
    fn new(rate: f64) -> Self {
        let window = ((rate * 0.05).round() as usize / 2 * 2).max(264);
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            lines: std::array::from_fn(|_| FractionalDelay::new(window + 16)),
            raw_lines: std::array::from_fn(|_| FractionalDelay::new(window + 16)),
            taps: hilbert_taps(),
            hilbert_hist: [[0.; TAPS]; 2],
            hilbert_pos: 0,
            ssb_phase: 0.,
            phase: 0.5,
            window,
            tail: 0,
            low: [[0.; 2]; 2],
        }
    }
}

impl PluginInstance for Instance {
    fn prepare(&mut self, rate: f64, _: u32) {
        let window = ((rate * 0.05).round() as usize / 2 * 2).max(264);
        self.rate = rate;
        self.window = window;
        self.controls.set_rate(rate);
        self.lines = std::array::from_fn(|_| FractionalDelay::new(window + 16));
        self.raw_lines = std::array::from_fn(|_| FractionalDelay::new(window + 16));
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        let align_delay = (self.window / 2 + 8 - HILBERT_DELAY) as f64;
        for n in 0..ctx.frames {
            let v = self.controls.next();
            let mode = v[3].round() as u8;
            let ratio = match mode {
                1 => (v[5] / v[4].max(20.)).clamp(0.25, 4.0),
                2 => 1.0,
                _ => 2f64.powf((v[0] + v[1] * 0.01) / 12.),
            };
            let second = (self.phase + 0.5).fract();
            let weight = 0.5 - 0.5 * (std::f64::consts::TAU * self.phase).cos();
            let gain = crate::effects::db_to_linear(v[2]);
            let mut active = false;
            let coefficient = 1.
                - (-std::f64::consts::TAU * (self.rate * 0.45 / ratio.max(1.)) / self.rate).exp();
            let (ssb_sin, ssb_cos) = if mode == 2 {
                (self.ssb_phase * std::f64::consts::TAU).sin_cos()
            } else {
                (0., 1.)
            };

            for ch in 0..2 {
                let raw = ctx.inputs[ch][n];
                active |= raw.abs() > 1e-9;

                // Keep latency-aligned raw history warm for click-free mode switches.
                let aligned = self.raw_lines[ch].read(align_delay);
                self.raw_lines[ch].push(raw);
                self.hilbert_hist[ch][self.hilbert_pos] = aligned;

                // Keep grain delay lines warm across all modes.
                let a = self.lines[ch].read(8. + self.phase * self.window as f64);
                let b = self.lines[ch].read(8. + second * self.window as f64);
                let grain_out = a * weight as f32 + b * (1. - weight) as f32;

                let mut x = raw as f64;
                for state in &mut self.low[ch] {
                    *state += coefficient * (x - *state);
                    if state.abs() < 1e-20 {
                        *state = 0.;
                    }
                    x = *state;
                }
                self.lines[ch].push(if ratio > 1.00001 { x as f32 } else { raw });

                ctx.outputs[ch][n] = if mode == 2 {
                    let real = self.hilbert_hist[ch]
                        [(self.hilbert_pos + TAPS - HILBERT_DELAY) % TAPS]
                        as f64;
                    let mut imag = 0.;
                    for k in (1..TAPS).step_by(2) {
                        imag += self.taps[k]
                            * self.hilbert_hist[ch][(self.hilbert_pos + TAPS - k) % TAPS] as f64;
                    }
                    ((real * ssb_cos - imag * ssb_sin) * gain as f64) as f32
                } else {
                    grain_out * gain
                };
            }

            self.hilbert_pos = (self.hilbert_pos + 1) % TAPS;
            self.ssb_phase = (self.ssb_phase + v[6] / self.rate).rem_euclid(1.);
            self.phase = (self.phase + (1. - ratio) / self.window as f64).rem_euclid(1.);
            self.tail = if active {
                (self.window + 8) as u64
            } else {
                self.tail.saturating_sub(1)
            };
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        self.phase = 0.5;
        self.ssb_phase = 0.;
        self.hilbert_pos = 0;
        self.hilbert_hist = [[0.; TAPS]; 2];
        self.tail = 0;
        self.low = [[0.; 2]; 2];
        for l in &mut self.lines {
            l.reset();
        }
        for l in &mut self.raw_lines {
            l.reset();
        }
    }

    fn tail_frames(&self) -> u64 {
        self.tail
    }

    fn latency_frames(&self) -> u64 {
        (self.window / 2 + 8) as u64
    }
}
