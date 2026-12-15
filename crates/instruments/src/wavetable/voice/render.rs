use super::{oscillator::OscModulation, Voice, VoiceContext, FILTER_CHUNK};
use oxitone_dsp::envelope::AdsrStage;

#[inline(always)]
fn wrap_unit(p: f64) -> f64 {
    if (0.0..1.0).contains(&p) {
        p
    } else if (1.0..2.0).contains(&p) {
        p - 1.0
    } else {
        let w = p.rem_euclid(1.0);
        if w >= 1.0 {
            0.0
        } else {
            w
        }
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
            && ctx.advanced.levels == [1.0, 1.0, 0.]
            && ctx.custom.iter().all(Vec::is_empty);
        let inv_declick = 1.0 / (self.declick_total + 1) as f32;
        let mut i = 0usize;
        while i < frames {
            let update = self.control_remaining == 0;
            if update {
                self.control_remaining =
                    if ctx.fenv_amount_semis != 0.0 && self.fenv.stage() == AdsrStage::Attack {
                        8
                    } else {
                        FILTER_CHUNK
                    };
            }
            let end = (i + self.control_remaining).min(frames);
            if update {
                self.update_tick(ctx, i);
            }
            let freq = self.render_freq;
            let performance = &ctx.config.performance;
            let lfo2_inc = performance
                .key_ratio
                .map_or(ctx.advanced.lfo2_increment, |ratio| {
                    (freq * ratio * inv_sr).min(0.49)
                });
            let (incs_a, mask_a) = self.osc_a.increments(self.pitches[0], inv_sr, nyquist);
            let (incs_b, mask_b) = self.osc_b.increments(self.pitches[1], inv_sr, nyquist);
            let (incs_c, mask_c) = self.osc_c.increments(self.pitches[2], inv_sr, nyquist);
            let step_count = (end - i) as f64;
            if !ctx.advanced.uses_c {
                self.osc_c.skip_samples(&incs_c, step_count);
            }
            let sub_hz = freq * ctx.motion.sub_ratio;
            let sub_inc = sub_hz * inv_sr;

            if simple {
                for (curve, phase) in ctx.advanced.curves.iter().zip(&mut self.curve_phases) {
                    curve.advance(phase, step_count);
                }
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
                        self.emit_sample(l * e, r * e, inv_declick, &mut out_l[k], &mut out_r[k]);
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
                        self.emit_sample(l * e, r * e, inv_declick, &mut out_l[k], &mut out_r[k]);
                    }
                }
                self.motion.phase =
                    wrap_unit(self.motion.phase + ctx.motion.increment * step_count);
                self.motion.sub_phase = wrap_unit(self.motion.sub_phase + sub_inc * step_count);
                self.lfo2_phase = wrap_unit(self.lfo2_phase + lfo2_inc * step_count);
            } else {
                let sub_active = ctx.advanced.uses_sub && sub_hz < nyquist;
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
                    for (curve, phase) in ctx.advanced.curves.iter().zip(&mut self.curve_phases) {
                        curve.advance(phase, 1.);
                    }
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
                        &incs_b,
                        mask_b,
                        OscModulation {
                            position: position_b,
                            warp: (ctx.advanced.warps[1] + modulation[5]).clamp(0., 1.),
                            warp2: modulation[25],
                            phase_mod: 0.,
                        },
                    );
                    let fm = (ctx.advanced.fm + modulation[6]).clamp(0., 1.);
                    let (mut al, mut ar) = self.osc_a.render_sample(
                        ctx,
                        0,
                        &incs_a,
                        mask_a,
                        OscModulation {
                            position: position_a,
                            warp: (ctx.advanced.warps[0] + modulation[4]).clamp(0., 1.),
                            warp2: modulation[24],
                            phase_mod: (bl + br) as f64 * 0.25 * fm as f64,
                        },
                    );
                    let ring = (ctx.advanced.ring + modulation[7]).clamp(0., 1.);
                    if ring != 0.0 {
                        al *= 1. - ring + ring * bl;
                        ar *= 1. - ring + ring * br;
                    }
                    let blend = (ctx.mix[k] + modulation[8]).clamp(0., 1.);
                    let level = |idx: usize| {
                        (ctx.advanced.levels[idx] + modulation[13 + idx]).clamp(0., 1.)
                    };
                    let ma = (1.0 - blend) * level(0);
                    let mb = blend * level(1);
                    let (cl, cr) = if ctx.advanced.uses_c {
                        let (l, r) = self.osc_c.render_sample(
                            ctx,
                            2,
                            &incs_c,
                            mask_c,
                            OscModulation {
                                position: (ctx.advanced.position_c + modulation[11]).clamp(0., 1.),
                                warp: (ctx.advanced.warps[2] + modulation[12]).clamp(0., 1.),
                                warp2: modulation[26],
                                phase_mod: 0.,
                            },
                        );
                        (l * level(2), r * level(2))
                    } else {
                        (0., 0.)
                    };
                    let noise_level = (ctx.motion.noise_level + modulation[16]).clamp(0., 1.);
                    let noise = if noise_level == 0. {
                        0.
                    } else {
                        self.motion.noise() * noise_level * std::f32::consts::FRAC_1_SQRT_2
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
                        sample
                            * (ctx.motion.sub_level + modulation[17]).clamp(0., 1.)
                            * std::f32::consts::FRAC_1_SQRT_2
                    };
                    self.motion.sub_phase = wrap_unit(self.motion.sub_phase + sub_inc);
                    let (first, second, noise) = if let Some(buses) = &performance.buses {
                        let inputs = [
                            [al * ma, ar * ma],
                            [bl * mb, br * mb],
                            [cl, cr],
                            [noise, noise],
                        ];
                        (buses[0].process(inputs), buses[1].process(inputs), 0.)
                    } else {
                        ([al * ma, ar * ma], [bl * mb + cl, br * mb + cr], noise)
                    };
                    let l = ctx.advanced.filter2.process(
                        &mut self.filter_l,
                        &mut self.second[0],
                        first[0],
                        second[0],
                        noise,
                    ) + sub;
                    let r = ctx.advanced.filter2.process(
                        &mut self.filter_r,
                        &mut self.second[1],
                        first[1],
                        second[1],
                        noise,
                    ) + sub;
                    let e = self.amp.next_sample()
                        * self.gain.next_sample()
                        * (1. - ctx.motion.level * (1. - lfo) * 0.5)
                        * (1. + modulation[10]).clamp(0., 2.);
                    self.fenv.next_sample();
                    self.mod_env.next_sample();
                    let [left, right] = performance.stereo.as_ref().map_or([1., 1.], |s| {
                        s.gains(super::super::modulation::lfo_value(
                            ctx.advanced.lfo2_shape,
                            self.lfo2_phase,
                        ) as f32)
                    });
                    self.lfo2_phase = wrap_unit(self.lfo2_phase + lfo2_inc);
                    let pan = modulation[9].clamp(-1., 1.);
                    let vl = l * e * (1. - pan.max(0.)) * left;
                    let vr = r * e * (1. + pan.min(0.)) * right;
                    self.emit_sample(vl, vr, inv_declick, &mut out_l[k], &mut out_r[k]);
                }
            }
            self.advance_glide(step_count);
            self.control_remaining -= end - i;
            i = end;
        }
    }

    #[inline(always)]
    fn emit_sample(
        &mut self,
        mut vl: f32,
        mut vr: f32,
        inv_declick: f32,
        out_l: &mut f32,
        out_r: &mut f32,
    ) {
        if self.declick_left > 0 {
            let fade = self.declick_left as f32 * inv_declick;
            vl = self.carry_l * fade + vl * (1.0 - fade);
            vr = self.carry_r * fade + vr * (1.0 - fade);
            self.declick_left -= 1;
        }
        self.last_l = vl;
        self.last_r = vr;
        *out_l += vl;
        *out_r += vr;
    }
}
