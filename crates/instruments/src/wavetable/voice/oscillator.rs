use super::{Voice, VoiceContext};
use crate::wavetable::{
    audio::Cursor,
    banks,
    modulation::{lfo_value, matrix as a},
};
use oxitone_dsp::gain_pan::equal_power_gains;
use oxitone_dsp::oscillator::{Wavetable, WavetableReader};
use oxitone_dsp::unison::{plan_unison, MAX_UNISON};

/// One oscillator's unison stack: readers plus the precomputed mix plan.
pub struct OscState {
    pub cursors: Vec<Cursor>,
    pub readers: [WavetableReader; MAX_UNISON],
    /// Per-unison frequency ratios, with the osc pitch offset folded in.
    pub ratios: [f64; MAX_UNISON],
    pub gain_l: [f32; MAX_UNISON],
    pub gain_r: [f32; MAX_UNISON],
    pub count: usize,
    pub wide: bool,
    pub seed: u32,
}

impl OscState {
    pub(super) fn new() -> Self {
        Self {
            readers: core::array::from_fn(|_| WavetableReader::new()),
            cursors: Vec::new(),
            ratios: [1.0; MAX_UNISON],
            gain_l: [0.0; MAX_UNISON],
            gain_r: [0.0; MAX_UNISON],
            count: 1,
            wide: false,
            seed: 0,
        }
    }

    pub fn start_phases(&mut self, phase: f64, spread: f64) {
        let mut seed = self.seed;
        for (u, reader) in self.readers.iter_mut().enumerate() {
            let offset = if self.wide && self.count > 1 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                seed as f64 / 4294967296.
            } else {
                u as f64 / self.count.max(1) as f64
            };
            let start = phase + spread * offset;
            reader.set_phase(start);
            if let Some(cursor) = self.cursors.get_mut(u) {
                cursor.reset(start);
            }
        }
    }

    /// Rebuild the unison plan and re-select mip levels at control rate.
    pub fn configure(
        &mut self,
        table: &Wavetable,
        base_freq: f64,
        pitch_semis: f64,
        unison: usize,
        detune_cents: f64,
        spread: f32,
    ) {
        let plan = plan_unison(unison, detune_cents, spread);
        let pitch_ratio = 2f64.powf(pitch_semis / 12.0);
        self.count = plan.count;
        for u in 0..plan.count {
            let ratio = plan.ratios[u] * pitch_ratio;
            self.ratios[u] = ratio;
            let pan = if self.wide {
                let opposite = plan.count - 1 - u;
                let side = if u.min(opposite) % 2 == 0 { 1. } else { -1. };
                match u.cmp(&opposite) {
                    std::cmp::Ordering::Equal => 0.,
                    std::cmp::Ordering::Less => -side * spread,
                    std::cmp::Ordering::Greater => side * spread,
                }
            } else {
                plan.pans[u]
            };
            let (gl, gr) = equal_power_gains(pan);
            self.gain_l[u] = gl * plan.gains[u];
            self.gain_r[u] = gr * plan.gains[u];
            self.readers[u].prepare(table, base_freq * ratio);
        }
    }
}

pub(super) struct OscModulation {
    pub position: f32,
    pub warp: f32,
    pub warp2: f32,
    pub phase_mod: f64,
}

/// Modulation sources that change within a note: LFO values, the amp, filter and modulation
/// envelope levels, and the phases of the drawn curves.
pub(super) struct MovingSources {
    pub lfos: [f32; 2],
    pub envelopes: [f32; 3],
    pub curves: [f64; 2],
}

impl Voice {
    pub fn reset_curves(&mut self) {
        self.curve_phases.fill(0.);
    }

    pub fn configure_c(&mut self, v: &[f64], tables: &[oxitone_dsp::oscillator::Wavetable]) {
        let c = &v[a::OSC_C..];
        self.osc_c.configure(
            &tables[c[0] as usize],
            self.base_freq,
            c[1] + 12. * c[12],
            c[2] as usize,
            c[3],
            c[4] as f32,
        );
    }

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

    /// Evaluate the matrix; note-wide sources come from the voice itself.
    #[inline]
    pub(super) fn matrix(&self, ctx: &VoiceContext<'_>, moving: &MovingSources) -> a::Modulation {
        let m = ctx.advanced.macros;
        ctx.advanced.evaluate(&[
            0.,
            moving.lfos[0],
            moving.lfos[1],
            moving.envelopes[0],
            moving.envelopes[1],
            moving.envelopes[2],
            self.velocity,
            ((self.note as f32 - 60.) / 60.).clamp(-1., 1.),
            self.note_random,
            m[0],
            m[1],
            m[2],
            m[3],
            ctx.advanced.curves[0].value(moving.curves[0]),
            ctx.advanced.curves[1].value(moving.curves[1]),
            self.poly_pressure.unwrap_or(self.expression.pressure),
            self.expression.slide,
            self.expression.bend,
        ])
    }

    /// Sources as they stand at the current sample.
    #[inline(always)]
    pub(super) fn moving_sources(&self, ctx: &VoiceContext<'_>, lfo1: f32) -> MovingSources {
        let lfo2 = if ctx.advanced.uses_lfo2 {
            lfo_value(ctx.advanced.lfo2_shape, self.lfo2_phase) as f32
        } else {
            0.
        };
        MovingSources {
            lfos: [lfo1, lfo2],
            envelopes: [self.amp.level(), self.fenv.level(), self.mod_env.level()],
            curves: self.curve_phases,
        }
    }
}

impl OscState {
    #[inline(always)]
    pub fn render_basic_sample(
        &mut self,
        table: &oxitone_dsp::oscillator::Wavetable,
        incs: &[f64],
        glide: f64,
        active_mask: u16,
    ) -> (f32, f32) {
        let (mut left, mut right) = (0.0f32, 0.0f32);
        for u in 0..self.count {
            let sample = self.readers[u].next_with_inc(table, incs[u] * glide);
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

    // Inline so the per-sample modulation values can stay in registers.
    #[inline(always)]
    pub(super) fn render_sample(
        &mut self,
        ctx: &VoiceContext<'_>,
        index: usize,
        incs: &[f64],
        glide: f64,
        active_mask: u16,
        modulation: OscModulation,
    ) -> (f32, f32) {
        let OscModulation {
            position,
            warp,
            warp2,
            phase_mod,
        } = modulation;
        let layer = &ctx.config.layers[index];
        if let Some(audio) = &layer.audio {
            let (mut left, mut right) = (0., 0.);
            for u in 0..self.count {
                let inc = incs[u] * glide;
                let x = self.cursors[u].sample(audio, position, inc, ctx.sample_rate, phase_mod);
                if active_mask & (1 << u) != 0 {
                    left += x * self.gain_l[u];
                    right += x * self.gain_r[u];
                }
            }
            return (left, right);
        }
        let (a, b, blend) = if ctx.advanced.banks[index] == 0 {
            let custom = &ctx.custom[index];
            if !custom.is_empty() {
                let frame = position * (custom.len() - 1) as f32;
                let i = frame as usize;
                (
                    &custom[i],
                    &custom[(i + 1).min(custom.len() - 1)],
                    frame.fract(),
                )
            } else if index == 0 {
                (ctx.table_a, ctx.morph_a, position)
            } else if index == 1 {
                (ctx.table_b, ctx.morph_b, position)
            } else {
                (
                    &ctx.tables[ctx.advanced.wave_c],
                    &ctx.tables[ctx.advanced.morph_c],
                    position,
                )
            }
        } else {
            let (a, b, t) = banks::pair(ctx.advanced.banks[index], position);
            (&ctx.tables[a], &ctx.tables[b], t)
        };
        let warp_mode = ctx.advanced.warp_modes[index];
        let (second, amount) = layer.warp;
        if second == 0 && blend == 0. && (warp_mode == 0 || warp == 0.) && phase_mod == 0. {
            return self.render_basic_sample(a, incs, glide, active_mask);
        }
        let (mut left, mut right) = (0., 0.);
        for u in 0..self.count {
            let inc = incs[u] * glide;
            let sample = if second == 0 {
                self.readers[u].next_warped_with_inc(a, b, blend, inc, warp_mode, warp, phase_mod)
            } else {
                self.readers[u].next_chain(
                    a,
                    b,
                    blend,
                    inc,
                    [(warp_mode, warp), (second, (amount + warp2).clamp(0., 1.))],
                    phase_mod,
                )
            };
            if (active_mask & (1 << u)) != 0 {
                left += sample * self.gain_l[u];
                right += sample * self.gain_r[u];
            }
        }
        (left, right)
    }
}
