//! Control-rate filter, pitch and mip updates on the voice timeline.
use super::oscillator::MovingSources;
use super::{OscState, Start, Voice, VoiceContext, FILTER_CHUNK};
use crate::control_ramp::Ramp;
use crate::voice_filter::Tuning;
use crate::wavetable::modulation::{lfo_value, matrix::TARGETS};
use oxitone_dsp::biquad::resonance_q;
use oxitone_dsp::envelope::{Adsr, AdsrStage};
use oxitone_dsp::unison::MAX_UNISON;

/// Everything that is evaluated once per tick, at one moment of the voice timeline.
struct Controls {
    filter: Option<Tuning>,
    filter2: Option<Tuning>,
    pitches: [f64; 4],
}

impl Voice {
    /// Envelope attacks move fastest and get shorter ticks.
    fn tick_length(&self, ctx: &VoiceContext<'_>) -> usize {
        let routed = |source: u32| ctx.advanced.control_sources & (1 << source) != 0;
        let attacking = |env: &Adsr| env.stage() == AdsrStage::Attack;
        if (ctx.fenv_amount_semis != 0. || routed(4)) && attacking(&self.fenv)
            || routed(3) && attacking(&self.amp)
            || routed(5) && attacking(&self.mod_env)
        {
            FILTER_CHUNK / 4
        } else {
            FILTER_CHUNK
        }
    }

    /// Controls `ahead` samples from now, if the note and its parameters stay as they are.
    /// Smoothed parameters are read at frame `i`; they are not known any further.
    fn controls(&self, ctx: &VoiceContext<'_>, i: usize, ahead: usize) -> Controls {
        let samples = ahead as f64;
        let lfo = ctx
            .motion
            .value(self.motion.phase + ctx.motion.increment * samples);
        let fenv = if ctx.fenv_amount_semis != 0. {
            f64::from(self.fenv.level_after(ahead as u32))
        } else {
            0.
        };
        let modulation = if ctx.advanced.control_sources == 0 {
            [0.; TARGETS]
        } else {
            let lfo2 = self.lfo2_phase + self.lfo2_increment(ctx) * samples;
            let mut curves = self.curve_phases;
            for (curve, phase) in ctx.advanced.curves.iter().zip(&mut curves) {
                curve.advance(phase, samples);
            }
            self.matrix(
                ctx,
                &MovingSources {
                    lfos: [lfo as f32, lfo_value(ctx.advanced.lfo2_shape, lfo2) as f32],
                    envelopes: [&self.amp, &self.fenv, &self.mod_env]
                        .map(|env| env.level_after(ahead as u32)),
                    curves,
                },
            )
        };
        let filter = ctx.filter_kind.map(|kind| {
            let semitones = ctx.fenv_amount_semis * fenv
                + ctx.motion.cutoff * lfo
                + f64::from(modulation[1]) * 48.;
            let cutoff = (f64::from(ctx.cutoff_curve[i]) * 2f64.powf(semitones / 12.0))
                .clamp(10.0, ctx.sample_rate * 0.49);
            let resonance = (ctx.resonance_curve[i] + modulation[18]).clamp(0., 1.);
            Tuning::new(
                kind,
                ctx.sample_rate,
                cutoff,
                resonance_q(f64::from(resonance)),
            )
        });
        let freq = 440.0
            * 2f64.powf(
                (self.note_glide.pitch_after(samples) - 69.0
                    + self.expression.semitones
                    + ctx.motion.pitch * lfo
                    + f64::from(modulation[0]) * 24.)
                    / 12.0,
            );
        let shifted = |offset: f32| {
            if offset == 0. {
                freq
            } else {
                freq * 2f64.powf(f64::from(offset) * 2.)
            }
        };
        Controls {
            filter,
            filter2: ctx
                .advanced
                .filter2
                .tuning(ctx.sample_rate, modulation[19], modulation[20]),
            pitches: [
                freq,
                shifted(modulation[21]),
                shifted(modulation[22]),
                shifted(modulation[23]),
            ],
        }
    }

    /// Cycles of LFO 2 per sample at the pitch this tick ends on.
    pub(super) fn lfo2_increment(&self, ctx: &VoiceContext<'_>) -> f64 {
        match ctx.config.performance.key_ratio {
            Some(ratio) => (self.pitches[0].end() * ratio / ctx.sample_rate).min(0.49),
            None => ctx.advanced.lfo2_increment,
        }
    }

    /// Begin a tick at frame `i`: evaluate its end and glide there from the current values.
    pub(super) fn begin_tick(&mut self, ctx: &VoiceContext<'_>, i: usize) {
        if self.start != Start::Continue {
            let now = self.controls(ctx, i, 0);
            self.pitches = now.pitches.map(Ramp::fixed);
            if self.start == Start::Fresh {
                self.filter.snap(now.filter);
                self.filter2.snap(now.filter2);
            }
            self.start = Start::Continue;
        }
        let length = self.tick_length(ctx);
        let end = self.controls(ctx, i, length);
        let left = self.tick.left();
        self.tick.begin(length);
        self.filter.aim(left, end.filter);
        self.filter2.aim(left, end.filter2);
        for ((ramp, glide), hz) in self
            .pitches
            .iter_mut()
            .zip(&mut self.glides)
            .zip(end.pitches)
        {
            ramp.aim(left, hz);
            *glide = ramp.relative(&self.tick);
        }
        self.tune_filters(1.);
        self.select_mips(ctx);
    }

    /// Tune the filters for the sample with the share `left` of the tick to go. Kept out of
    /// the render loop, which only calls this while a filter moves.
    #[inline(never)]
    pub(super) fn tune_filters(&mut self, left: f64) {
        self.filter
            .tune(left, [&mut self.filter_l, &mut self.filter_r]);
        self.filter2.tune(left, self.second.each_mut());
    }

    /// Keep every harmonic below Nyquist at the highest pitch inside the tick.
    fn select_mips(&mut self, ctx: &VoiceContext<'_>) {
        let highest = self.pitches.map(Ramp::highest);
        if highest != self.prepared {
            self.prepared = highest;
            let pitches = [highest[1], highest[2], highest[3]];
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
                highest[0] * ctx.motion.sub_ratio,
            );
        }
    }
}

impl OscState {
    /// Phase increments at the end of a pitch ramp. The mask leaves out unison voices that
    /// reach Nyquist anywhere on it.
    pub(super) fn increments(
        &self,
        pitch: Ramp,
        inv_sr: f64,
        nyquist: f64,
    ) -> ([f64; MAX_UNISON], u16) {
        let mut incs = [0.; MAX_UNISON];
        let mut mask = 0;
        for u in 0..self.count {
            incs[u] = pitch.end() * self.ratios[u] * inv_sr;
            if pitch.highest() * self.ratios[u] < nyquist {
                mask |= 1 << u;
            }
        }
        (incs, mask)
    }
}
