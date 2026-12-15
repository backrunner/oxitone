//! Control-rate filter, pitch and mip updates on the voice timeline.
use super::{OscState, Voice, VoiceContext};
use oxitone_dsp::biquad::resonance_q;
use oxitone_dsp::unison::MAX_UNISON;

impl Voice {
    pub(super) fn update_tick(&mut self, ctx: &VoiceContext<'_>, i: usize) {
        let fenv = self.fenv.level() as f64;
        self.modulation = self.matrix(ctx);
        let modulation = if ctx.motion.enabled {
            ctx.motion.value(self.motion.phase)
        } else {
            0.0
        };
        let cutoff = (f64::from(ctx.cutoff_curve[i])
            * 2f64.powf(
                (ctx.fenv_amount_semis * fenv
                    + ctx.motion.cutoff * modulation
                    + self.modulation[1] as f64 * 48.)
                    / 12.0,
            ))
        .clamp(10.0, ctx.sample_rate * 0.49);
        let q = resonance_q(f64::from(
            (ctx.resonance_curve[i] + self.modulation[18]).clamp(0., 1.),
        ));
        let coeffs = ctx
            .filter_kind
            .map(|kind| crate::voice_filter::Coefficients::new(kind, ctx.sample_rate, cutoff, q));
        self.filter_l.set_optional(coeffs);
        self.filter_r.set_optional(coeffs);
        ctx.advanced.filter2.prepare(
            &mut self.second,
            ctx.sample_rate,
            self.modulation[19],
            self.modulation[20],
        );
        let freq = 440.0
            * 2f64.powf(
                (self.pitch_semis - 69.0
                    + self.expression.semitones
                    + ctx.motion.pitch * modulation
                    + self.modulation[0] as f64 * 24.)
                    / 12.0,
            );
        let pitches = std::array::from_fn(|i| {
            let offset = self.modulation[21 + i];
            if offset == 0. {
                freq
            } else {
                freq * 2f64.powf(offset as f64 * 2.)
            }
        });
        if freq != self.render_freq || pitches != self.pitches {
            self.render_freq = freq;
            self.pitches = pitches;
            let max_fm = (ctx.advanced.fm + ctx.advanced.fm_mod_max).clamp(0.0, 1.0) as f64;
            let fm_ratio = (pitches[1] / pitches[0].max(1.0)).clamp(0.5, 2.0);
            for (index, osc) in [&mut self.osc_a, &mut self.osc_b, &mut self.osc_c]
                .into_iter()
                .enumerate()
            {
                let max_w1 = (ctx.advanced.warps[index] + ctx.advanced.warp_mod_max[index])
                    .clamp(0.0, 1.0) as f64;
                let w1_mode = ctx.advanced.warp_modes[index];
                let warp = match w1_mode {
                    0 => 1.0,
                    3 if max_w1 > 0.0 => {
                        (1.0 + 11.0 * max_w1).max((1.0 + (7.0 * max_w1).ceil()).min(8.0))
                    }
                    _ => 1.0 + 11.0 * max_w1,
                };
                let (w2_mode, w2_base) = ctx.config.layers[index].warp;
                let max_w2 = (w2_base + ctx.advanced.warp2_mod_max[index]).clamp(0.0, 1.0) as f64;
                let warp2 = match w2_mode {
                    0 => 1.0,
                    1 => 1.0 + max_w2,
                    2 => 1.0 + 9.0 * max_w2,
                    _ if max_w2 > 0.0 => (1.0 + (7.0 * max_w2).ceil()).min(8.0),
                    _ => 1.0,
                };
                let warp = warp * warp2;
                let fm = if index == 0 && ctx.advanced.fm_bandwidth && max_fm > 0.0 {
                    (1.0 + 15.0 * max_fm * fm_ratio).clamp(1.0, 24.0)
                } else {
                    1.0
                };
                for u in 0..osc.count {
                    osc.readers[u].prepare(ctx.table_a, pitches[index] * osc.ratios[u] * warp * fm);
                }
            }
        }
        if ctx.advanced.uses_sub && ctx.sub_wave != 0 {
            self.sub_reader.prepare(
                &ctx.tables[super::super::banks::sub_table(ctx.sub_wave)],
                freq * ctx.motion.sub_ratio,
            );
        }
    }
}

impl OscState {
    pub(super) fn increments(
        &self,
        pitch: f64,
        inv_sr: f64,
        nyquist: f64,
    ) -> ([f64; MAX_UNISON], u16) {
        let mut incs = [0.; MAX_UNISON];
        let mut mask = 0;
        for u in 0..self.count {
            let hz = pitch * self.ratios[u];
            incs[u] = hz * inv_sr;
            if hz < nyquist {
                mask |= 1 << u;
            }
        }
        (incs, mask)
    }
}
