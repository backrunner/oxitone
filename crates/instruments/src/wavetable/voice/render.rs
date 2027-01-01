use super::{oscillator::OscModulation, Voice, VoiceContext};
use crate::control_ramp::Relative;
use crate::wavetable::modulation::matrix::TARGETS;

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
            if self.tick.due() {
                self.begin_tick(ctx, i);
            }
            let end = (i + self.tick.remaining()).min(frames);
            let performance = &ctx.config.performance;
            let lfo2_inc = self.lfo2_increment(ctx);
            let lfo2_glide = match performance.key_ratio {
                Some(_) => self.glides[0],
                None => Relative::STILL,
            };
            let (incs_a, mask_a) = self.osc_a.increments(self.pitches[1], inv_sr, nyquist);
            let (incs_b, mask_b) = self.osc_b.increments(self.pitches[2], inv_sr, nyquist);
            let (incs_c, mask_c) = self.osc_c.increments(self.pitches[3], inv_sr, nyquist);
            let steps = end - i;
            let remaining = self.tick.remaining();
            let [note_glide, glide_a, glide_b, glide_c] = self.glides;
            if !ctx.advanced.uses_c {
                self.osc_c
                    .skip_samples(&incs_c, glide_c.travel(remaining, steps));
            }
            let sub_inc = self.pitches[0].end() * ctx.motion.sub_ratio * inv_sr;
            let filters_moving = self.filter.is_moving() || self.filter2.is_moving();
            let tick = self.tick;
            let mut left = remaining as f64;

            if simple {
                for (curve, phase) in ctx.advanced.curves.iter().zip(&mut self.curve_phases) {
                    curve.advance(phase, steps as f64);
                }
                let b_silent = ctx.mix[i..end].iter().all(|&m| m == 0.0);
                if b_silent {
                    self.osc_b
                        .skip_samples(&incs_b, glide_b.travel(remaining, steps));
                    for k in i..end {
                        if filters_moving {
                            self.tune_filters(tick.left_at(left));
                        }
                        let glide = glide_a.at(left);
                        left -= 1.;
                        let (al, ar) =
                            self.osc_a
                                .render_basic_sample(ctx.table_a, &incs_a, glide, mask_a);
                        let l = self.filter_l.next(al);
                        let r = self.filter_r.next(ar);
                        let e = self.amp.next_sample() * self.gain.next_sample();
                        self.fenv.next_sample();
                        self.mod_env.next_sample();
                        self.emit_sample(l * e, r * e, inv_declick, &mut out_l[k], &mut out_r[k]);
                    }
                } else {
                    for k in i..end {
                        if filters_moving {
                            self.tune_filters(tick.left_at(left));
                        }
                        let [glide_a, glide_b] = [glide_a, glide_b].map(|g| g.at(left));
                        left -= 1.;
                        let (bl, br) =
                            self.osc_b
                                .render_basic_sample(ctx.table_b, &incs_b, glide_b, mask_b);
                        let (al, ar) =
                            self.osc_a
                                .render_basic_sample(ctx.table_a, &incs_a, glide_a, mask_a);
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
                let travel = |glide: Relative| glide.travel(remaining, steps);
                self.motion.phase =
                    wrap_unit(self.motion.phase + ctx.motion.increment * steps as f64);
                self.motion.sub_phase =
                    wrap_unit(self.motion.sub_phase + sub_inc * travel(note_glide));
                self.lfo2_phase = wrap_unit(self.lfo2_phase + lfo2_inc * travel(lfo2_glide));
            } else {
                let sub_active = ctx.advanced.uses_sub
                    && self.pitches[0].highest() * ctx.motion.sub_ratio < nyquist;
                let sub_table = if sub_active && ctx.sub_wave != 0 {
                    Some(&ctx.tables[super::super::banks::sub_table(ctx.sub_wave)])
                } else {
                    None
                };
                for k in i..end {
                    if filters_moving {
                        self.tune_filters(tick.left_at(left));
                    }
                    let [note_glide, glide_a, glide_b, glide_c, lfo2_glide] =
                        [note_glide, glide_a, glide_b, glide_c, lfo2_glide].map(|g| g.at(left));
                    left -= 1.;
                    let lfo = ctx.motion.value(self.motion.phase) as f32;
                    let modulation = if ctx.advanced.audio_routes {
                        self.matrix(ctx, &self.moving_sources(ctx, lfo))
                    } else {
                        [0.; TARGETS]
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
                        glide_b,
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
                        glide_a,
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
                            glide_c,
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
                                self.sub_reader.next_with_inc(tbl, sub_inc * note_glide)
                            }
                        };
                        sample
                            * (ctx.motion.sub_level + modulation[17]).clamp(0., 1.)
                            * std::f32::consts::FRAC_1_SQRT_2
                    };
                    self.motion.sub_phase = wrap_unit(self.motion.sub_phase + sub_inc * note_glide);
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
                    self.lfo2_phase = wrap_unit(self.lfo2_phase + lfo2_inc * lfo2_glide);
                    let pan = modulation[9].clamp(-1., 1.);
                    let vl = l * e * (1. - pan.max(0.)) * left;
                    let vr = r * e * (1. + pan.min(0.)) * right;
                    self.emit_sample(vl, vr, inv_declick, &mut out_l[k], &mut out_r[k]);
                }
            }
            self.tick.advance(steps);
            self.note_glide.advance(steps);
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
