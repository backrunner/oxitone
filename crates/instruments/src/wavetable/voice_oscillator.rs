use super::super::{advanced as a, banks, motion::lfo_value};
use super::{OscState, Voice, VoiceContext};

impl Voice {
    pub fn configure_envelopes(&mut self, v: &[f64]) {
        self.amp
            .set_curves(v[a::CURVES], v[a::CURVES + 1], v[a::CURVES + 2]);
        self.fenv
            .set_curves(v[a::CURVES + 3], v[a::CURVES + 4], v[a::CURVES + 5]);
        self.mod_env
            .set_curves(v[a::CURVES + 6], v[a::CURVES + 7], v[a::CURVES + 8]);
        self.mod_env.set_params(
            v[a::ENV],
            v[a::ENV + 1],
            v[a::ENV + 2] as f32,
            v[a::ENV + 3],
        );
    }

    #[inline]
    pub fn matrix(&self, ctx: &VoiceContext<'_>) -> [f32; 11] {
        if ctx.advanced.route_count == 0 {
            return [0.; 11];
        }
        let lfo1 = lfo_value(ctx.motion.shape, self.motion.phase) as f32;
        self.matrix_with_lfo1(ctx, lfo1)
    }

    #[inline]
    pub fn matrix_with_lfo1(&self, ctx: &VoiceContext<'_>, lfo1: f32) -> [f32; 11] {
        if ctx.advanced.route_count == 0 {
            return [0.; 11];
        }
        let m = ctx.advanced.macros;
        ctx.advanced.evaluate(&[
            0.,
            lfo1,
            if ctx.advanced.uses_lfo2 {
                lfo_value(ctx.advanced.lfo2_shape, self.lfo2_phase) as f32
            } else {
                0.
            },
            self.amp.level(),
            self.fenv.level(),
            self.mod_env.level(),
            self.velocity,
            ((self.note as f32 - 60.) / 60.).clamp(-1., 1.),
            self.note_random,
            m[0],
            m[1],
            m[2],
            m[3],
        ])
    }
}

impl OscState {
    #[inline(always)]
    pub fn render_basic_sample(
        &mut self,
        table: &oxitone_dsp::oscillator::Wavetable,
        incs: &[f64],
        active_mask: u16,
    ) -> (f32, f32) {
        let (mut left, mut right) = (0.0f32, 0.0f32);
        for u in 0..self.count {
            let sample = self.readers[u].next_with_inc(table, incs[u]);
            if (active_mask & (1 << u)) != 0 {
                left += sample * self.gain_l[u];
                right += sample * self.gain_r[u];
            }
        }
        (left, right)
    }

    #[inline(always)]
    pub fn skip_samples(&mut self, incs: &[f64], steps: f64) {
        for u in 0..self.count {
            self.readers[u].skip(incs[u] * steps);
        }
    }

    #[inline]
    pub fn render_sample(
        &mut self,
        ctx: &VoiceContext<'_>,
        index: usize,
        position: f32,
        incs: &[f64],
        active_mask: u16,
        warp: f32,
        phase_mod: f64,
    ) -> (f32, f32) {
        let (a, b, blend) = if ctx.advanced.banks[index] == 0 {
            if index == 0 {
                (ctx.table_a, ctx.morph_a, position)
            } else {
                (ctx.table_b, ctx.morph_b, position)
            }
        } else {
            let (a, b, t) = banks::pair(ctx.advanced.banks[index], position);
            (&ctx.tables[a], &ctx.tables[b], t)
        };
        let warp_mode = ctx.advanced.warp_modes[index];
        if blend == 0. && (warp_mode == 0 || warp == 0.) && phase_mod == 0. {
            return self.render_basic_sample(a, incs, active_mask);
        }
        let (mut left, mut right) = (0., 0.);
        for u in 0..self.count {
            let sample = self.readers[u]
                .next_warped_with_inc(a, b, blend, incs[u], warp_mode, warp, phase_mod);
            if (active_mask & (1 << u)) != 0 {
                left += sample * self.gain_l[u];
                right += sample * self.gain_r[u];
            }
        }
        (left, right)
    }
}
