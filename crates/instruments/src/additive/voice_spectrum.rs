//! Control-rate spectral shape and stereo distribution of a single voice.
use super::{
    compute_spectrum, pan_sin_table, AdditiveVoice, PartialBin, SpectrumConfig, VoiceContext,
    MAX_PARTIALS,
};
use oxitone_dsp::gain_pan::equal_power_gains;

impl AdditiveVoice {
    pub(super) fn update_control(&mut self, ctx: &VoiceContext<'_>, frame: usize) {
        let lfo = crate::wavetable::lfo_value(ctx.lfo_shape, self.lfo_phase);
        let mod_val = f64::from(self.mod_env.level());
        let modulated_semis = self.pitch_semis + lfo * ctx.lfo_pitch;
        let base_freq = 440.0 * 2f64.powf((modulated_semis - 69.0) / 12.0);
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
        if self.spectrum != Some((base_freq, cfg)) {
            let mut bins = [PartialBin::default(); MAX_PARTIALS];
            self.active_partials = compute_spectrum(base_freq, ctx.sample_rate, &cfg, &mut bins);
            let inv_sr = 1. / ctx.sample_rate;
            for (idx, bin) in bins[..self.active_partials].iter().enumerate() {
                self.inc[idx] = bin.freq_hz * inv_sr;
                self.amplitudes[idx] = bin.amp;
            }
            self.spectrum = Some((base_freq, cfg));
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
        let mut damp = 1.0f64;
        for idx in 0..self.active_partials {
            if idx > 0 && ctx.harmonic_decay > 0.0 {
                damp *= damp_step;
                let next = self.partial_decay[idx] * damp as f32;
                self.partial_decay[idx] = if next < 1e-20 { 0. } else { next };
            }
            let mag = self.amplitudes[idx] * self.partial_decay[idx];
            self.amp_l[idx] = mag * self.pan_l[idx];
            self.amp_r[idx] = mag * self.pan_r[idx];
        }
    }
}
