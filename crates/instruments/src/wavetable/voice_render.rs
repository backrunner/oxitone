use super::{Voice, VoiceContext, FILTER_CHUNK};
use oxitone_dsp::biquad::resonance_q;
use oxitone_dsp::unison::MAX_UNISON;

#[inline(always)]
fn wrap_unit(p: f64) -> f64 {
    if p >= 0.0 && p < 1.0 {
        p
    } else if p >= 1.0 && p < 2.0 {
        p - 1.0
    } else {
        p.rem_euclid(1.0)
    }
}

impl Voice {
    /// Render `out_l.len()` frames, accumulating into the stereo output.
    /// RT-safe.
    pub fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32], ctx: &VoiceContext<'_>) {
        let frames = out_l.len();
        let inv_sr = 1.0 / ctx.sample_rate;
        let nyquist = ctx.sample_rate * 0.49;
        let simple = !ctx.motion.enabled
            && !ctx.advanced.enabled
            && ctx.motion.positions == [0.0, 0.0]
            && ctx.motion.sub_level == 0.0
            && ctx.motion.noise_level == 0.0
            && ctx.advanced.levels == [1.0, 1.0];
        let mut i = 0usize;
        while i < frames {
            let update = self.control_remaining == 0;
            if update {
                self.control_remaining = FILTER_CHUNK;
            }
            let end = (i + self.control_remaining).min(frames);
            if update {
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
                .clamp(10.0, ctx.sample_rate / 2.0 - 1.0);
                let q = resonance_q(f64::from(ctx.resonance_curve[i]));
                let coeffs = crate::voice_filter::Coefficients::new(
                    ctx.filter_kind,
                    ctx.sample_rate,
                    cutoff,
                    q,
                );
                self.filter_l.set_coeffs(coeffs);
                self.filter_r.set_coeffs(coeffs);
                let freq = 440.0
                    * 2f64.powf(
                        (self.pitch_semis - 69.0
                            + ctx.motion.pitch * modulation
                            + self.modulation[0] as f64 * 24.)
                            / 12.0,
                    );
                let pitch_changed = freq != self.render_freq;
                self.render_freq = freq;
                if pitch_changed {
                    let warp = |idx: usize| {
                        if ctx.advanced.warp_modes[idx] == 0 {
                            1.
                        } else {
                            12.
                        }
                    };
                    let fm = if ctx.advanced.fm_bandwidth { 16. } else { 1. };
                    for u in 0..self.osc_a.count {
                        self.osc_a.readers[u]
                            .prepare(ctx.table_a, freq * self.osc_a.ratios[u] * warp(0) * fm);
                    }
                    for u in 0..self.osc_b.count {
                        self.osc_b.readers[u]
                            .prepare(ctx.table_b, freq * self.osc_b.ratios[u] * warp(1));
                    }
                }
                if ctx.motion.sub_level != 0.0 && ctx.sub_wave != 0 {
                    self.sub_reader.prepare(
                        &ctx.tables[super::super::banks::sub_table(ctx.sub_wave)],
                        freq * ctx.motion.sub_ratio,
                    );
                }
            }
            let freq = self.render_freq;
            let mut incs_a = [0.0f64; MAX_UNISON];
            let mut mask_a = 0u16;
            for u in 0..self.osc_a.count {
                let hz = freq * self.osc_a.ratios[u];
                incs_a[u] = hz * inv_sr;
                if hz < nyquist {
                    mask_a |= 1 << u;
                }
            }
            let mut incs_b = [0.0f64; MAX_UNISON];
            let mut mask_b = 0u16;
            for u in 0..self.osc_b.count {
                let hz = freq * self.osc_b.ratios[u];
                incs_b[u] = hz * inv_sr;
                if hz < nyquist {
                    mask_b |= 1 << u;
                }
            }
            let step_count = (end - i) as f64;
            let sub_hz = freq * ctx.motion.sub_ratio;
            let sub_inc = sub_hz * inv_sr;

            if simple {
                let b_silent = ctx.mix[i..end].iter().all(|&m| m == 0.0);
                if b_silent {
                    self.osc_b.skip_samples(&incs_b, step_count);
                    for k in i..end {
                        let (al, ar) = self.osc_a.render_basic_sample(ctx.table_a, &incs_a, mask_a);
                        let l = self.filter_l.next(al);
                        let r = self.filter_r.next(ar);
                        let e = self.amp.next_sample() * self.gain.next_sample();
                        self.fenv.next_sample();
                        self.mod_env.next_sample();
                        out_l[k] += l * e;
                        out_r[k] += r * e;
                    }
                } else {
                    for k in i..end {
                        let (bl, br) = self.osc_b.render_basic_sample(ctx.table_b, &incs_b, mask_b);
                        let (al, ar) = self.osc_a.render_basic_sample(ctx.table_a, &incs_a, mask_a);
                        let mb = ctx.mix[k];
                        let ma = 1.0 - mb;
                        let l = self.filter_l.next(al * ma + bl * mb);
                        let r = self.filter_r.next(ar * ma + br * mb);
                        let e = self.amp.next_sample() * self.gain.next_sample();
                        self.fenv.next_sample();
                        self.mod_env.next_sample();
                        out_l[k] += l * e;
                        out_r[k] += r * e;
                    }
                }
                self.motion.phase =
                    wrap_unit(self.motion.phase + ctx.motion.increment * step_count);
                self.motion.sub_phase = wrap_unit(self.motion.sub_phase + sub_inc * step_count);
                self.lfo2_phase =
                    wrap_unit(self.lfo2_phase + ctx.advanced.lfo2_increment * step_count);
            } else {
                let sub_active = ctx.motion.sub_level != 0.0 && sub_hz < nyquist;
                let sub_table = if sub_active && ctx.sub_wave != 0 {
                    Some(&ctx.tables[super::super::banks::sub_table(ctx.sub_wave)])
                } else {
                    None
                };
                for k in i..end {
                    let lfo = ctx.motion.value(self.motion.phase) as f32;
                    let modulation = if ctx.advanced.audio_routes {
                        self.matrix_with_lfo1(ctx, lfo)
                    } else {
                        self.modulation
                    };
                    self.motion.phase = wrap_unit(self.motion.phase + ctx.motion.increment);
                    let position_a = (ctx.motion.positions[0]
                        + lfo * ctx.motion.positions_depth[0]
                        + modulation[2])
                        .clamp(0., 1.);
                    let position_b = (ctx.motion.positions[1]
                        + lfo * ctx.motion.positions_depth[1]
                        + modulation[3])
                        .clamp(0., 1.);
                    let (bl, br) = self.osc_b.render_sample(
                        ctx,
                        1,
                        position_b,
                        &incs_b,
                        mask_b,
                        (ctx.advanced.warps[1] + modulation[5]).clamp(0., 1.),
                        0.,
                    );
                    let fm = (ctx.advanced.fm + modulation[6]).clamp(0., 1.);
                    let (mut al, mut ar) = self.osc_a.render_sample(
                        ctx,
                        0,
                        position_a,
                        &incs_a,
                        mask_a,
                        (ctx.advanced.warps[0] + modulation[4]).clamp(0., 1.),
                        (bl + br) as f64 * 0.25 * fm as f64,
                    );
                    let ring = (ctx.advanced.ring + modulation[7]).clamp(0., 1.);
                    if ring != 0.0 {
                        al *= 1. - ring + ring * bl;
                        ar *= 1. - ring + ring * br;
                    }
                    let blend = (ctx.mix[k] + modulation[8]).clamp(0., 1.);
                    let ma = (1.0 - blend) * ctx.advanced.levels[0];
                    let mb = blend * ctx.advanced.levels[1];
                    let noise = if ctx.motion.noise_level == 0. {
                        0.
                    } else {
                        self.motion.noise()
                            * ctx.motion.noise_level
                            * std::f32::consts::FRAC_1_SQRT_2
                    };
                    let sub = if !sub_active {
                        0.
                    } else {
                        let sample = match sub_table {
                            None => crate::fast_sin_unit(self.motion.sub_phase),
                            Some(tbl) => {
                                self.sub_reader.set_phase(self.motion.sub_phase);
                                self.sub_reader.next_with_inc(tbl, sub_inc)
                            }
                        };
                        sample * ctx.motion.sub_level * std::f32::consts::FRAC_1_SQRT_2
                    };
                    self.motion.sub_phase = wrap_unit(self.motion.sub_phase + sub_inc);
                    let l = self.filter_l.next(al * ma + bl * mb + noise) + sub;
                    let r = self.filter_r.next(ar * ma + br * mb + noise) + sub;
                    let e = self.amp.next_sample()
                        * self.gain.next_sample()
                        * (1. - ctx.motion.level * (1. - lfo) * 0.5)
                        * (1. + modulation[10]).clamp(0., 2.);
                    self.fenv.next_sample();
                    self.mod_env.next_sample();
                    self.lfo2_phase = wrap_unit(self.lfo2_phase + ctx.advanced.lfo2_increment);
                    let pan = modulation[9].clamp(-1., 1.);
                    out_l[k] += l * e * (1. - pan.max(0.));
                    out_r[k] += r * e * (1. + pan.min(0.));
                }
            }
            self.advance_glide(step_count);
            self.control_remaining -= end - i;
            i = end;
        }
    }
}
