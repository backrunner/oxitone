//! Control-rate spectral shape and stereo distribution of a single voice.
use std::sync::OnceLock;

use super::{
    compute_spectrum, AdditiveVoice, PartialBin, SpectrumConfig, VoiceContext, CONTROL_CHUNK,
    MAX_PARTIALS,
};
use crate::control_ramp::Ramp;
use crate::wavetable::lfo_value;
use oxitone_dsp::gain_pan::equal_power_gains;

pub(in crate::additive) fn warm_pan_table() {
    pan_sin_table();
}

fn pan_sin_table() -> &'static [f32; MAX_PARTIALS] {
    static TABLE: OnceLock<[f32; MAX_PARTIALS]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|idx| {
            if idx == 0 {
                0.0
            } else {
                (idx as f32 * 1.93).sin()
            }
        })
    })
}

impl AdditiveVoice {
    fn base_freq(&self, semitones: f64, lfo: f64, ctx: &VoiceContext<'_>) -> f64 {
        440.0 * 2f64.powf((semitones + lfo * ctx.lfo_pitch - 69.0) / 12.0)
    }

    /// Begin a tick at `frame`: evaluate the pitch and spectrum at its end and move there.
    pub(super) fn begin_tick(&mut self, ctx: &VoiceContext<'_>, frame: usize) {
        let lfo_after =
            |samples: f64| lfo_value(ctx.lfo_shape, self.lfo_phase + ctx.lfo_inc * samples);
        let length = CONTROL_CHUNK as f64;
        if self.pitch_jump {
            self.pitch = Ramp::fixed(self.base_freq(self.note_glide.pitch(), lfo_after(0.), ctx));
            self.pitch_jump = false;
        }
        let end = self.base_freq(self.note_glide.pitch_after(length), lfo_after(length), ctx);
        // The first spectrum has nothing to move from, so it is taken where the note starts.
        let ahead = if self.amp_initialized {
            CONTROL_CHUNK
        } else {
            0
        };
        let lfo = lfo_after(ahead as f64);
        let mod_val = f64::from(self.mod_env.level_after(ahead as u32));
        self.pitch.aim(self.tick.left(), end);
        self.tick.begin(CONTROL_CHUNK);
        self.glide = self.pitch.relative(&self.tick);
        // Partials fade below Nyquist at the highest pitch inside the tick.
        let highest = self.pitch.highest();
        let formant_semis = mod_val * ctx.mod_formant + lfo * ctx.lfo_formant;
        let eff_formant = (f64::from(ctx.formant_curve[frame]) * 2f64.powf(formant_semis / 12.0))
            .clamp(40.0, 18_000.0);

        let cfg = SpectrumConfig {
            partials: ctx.partials,
            rolloff: f64::from(ctx.rolloff_curve[frame]) - mod_val * ctx.mod_rolloff * 1.2,
            even_odd: ctx.even_odd + lfo * ctx.lfo_even_odd,
            fundamental: f64::from(ctx.fundamental_curve[frame]),
            stretch: ctx.stretch,
            formant_hz: eff_formant,
            formant_width: ctx.formant_width,
            formant_depth: ctx.formant_depth,
            comb: ctx.comb,
            shimmer: ctx.shimmer,
        };
        // Pitch and spectral shape often hold while damping and panning continue.
        // Cache only the undamped magnitudes and phase increments.
        let mut prev_active = self.active_partials;
        if self.render_partials > prev_active {
            for idx in (prev_active..self.render_partials).rev() {
                if self.amp_l[idx].abs() > 1e-6 || self.amp_r[idx].abs() > 1e-6 {
                    prev_active = idx + 1;
                    break;
                }
            }
        }
        if self.spectrum != Some(([highest, end], cfg)) {
            let mut bins = [PartialBin::default(); MAX_PARTIALS];
            self.active_partials = compute_spectrum(highest, ctx.sample_rate, &cfg, &mut bins);
            let inv_sr = 1. / ctx.sample_rate;
            let settle = end / highest;
            let count = cfg.partials.clamp(1, MAX_PARTIALS);
            for (idx, bin) in bins[..count].iter().enumerate() {
                // Keep phase increment valid under Nyquist so outgoing partials ramp down cleanly.
                self.inc[idx] = (bin.freq_hz * inv_sr).clamp(0.0, 0.495) * settle;
                self.amplitudes[idx] = bin.amp;
            }
            for idx in count..MAX_PARTIALS {
                self.amplitudes[idx] = 0.0;
            }
            self.spectrum = Some(([highest, end], cfg));
        }
        let dt = self.elapsed as f64 / ctx.sample_rate;
        self.elapsed = 0;
        let spread = ctx.spread_curve[frame];
        if spread != self.last_spread {
            self.last_spread = spread;
            if spread == 0.0 {
                self.pan_l.fill(std::f32::consts::FRAC_1_SQRT_2);
                self.pan_r.fill(std::f32::consts::FRAC_1_SQRT_2);
            } else {
                let pan_sin = pan_sin_table();
                self.pan_l[0] = std::f32::consts::FRAC_1_SQRT_2;
                self.pan_r[0] = std::f32::consts::FRAC_1_SQRT_2;
                for idx in 1..MAX_PARTIALS {
                    let (gl, gr) = equal_power_gains(spread * pan_sin[idx]);
                    self.pan_l[idx] = gl;
                    self.pan_r[idx] = gr;
                }
            }
        }
        let damp_step = if ctx.harmonic_decay > 0.0 {
            (-ctx.harmonic_decay * 6.0 / 31.0 * dt).exp()
        } else {
            1.0
        };
        let count = ctx.partials.clamp(1, MAX_PARTIALS);
        if ctx.harmonic_decay > 0.0 {
            let mut damp = 1.0f64;
            for idx in 1..count {
                damp *= damp_step;
                let next = self.partial_decay[idx] * damp as f32;
                self.partial_decay[idx] = if next < 1e-20 { 0. } else { next };
            }
        }
        if !self.amp_initialized {
            self.render_partials = self.active_partials;
            for idx in 0..self.active_partials {
                let mag = self.amplitudes[idx] * self.partial_decay[idx];
                self.amp_l[idx] = mag * self.pan_l[idx];
                self.amp_r[idx] = mag * self.pan_r[idx];
            }
            for idx in self.active_partials..MAX_PARTIALS {
                self.amp_l[idx] = 0.0;
                self.amp_r[idx] = 0.0;
            }
            self.step_l.fill(0.0);
            self.step_r.fill(0.0);
            self.amp_initialized = true;
        } else {
            let span = prev_active.max(self.active_partials);
            self.render_partials = span;
            let inv_chunk = 1.0 / super::CONTROL_CHUNK as f32;
            for idx in 0..span {
                let mag = if idx < self.active_partials {
                    self.amplitudes[idx] * self.partial_decay[idx]
                } else {
                    0.0
                };
                let target_l = mag * self.pan_l[idx];
                let target_r = mag * self.pan_r[idx];
                self.step_l[idx] = (target_l - self.amp_l[idx]) * inv_chunk;
                self.step_r[idx] = (target_r - self.amp_r[idx]) * inv_chunk;
            }
            for idx in span..MAX_PARTIALS {
                self.amp_l[idx] = 0.0;
                self.amp_r[idx] = 0.0;
                self.step_l[idx] = 0.0;
                self.step_r[idx] = 0.0;
            }
        }
    }
}
