//! Control-rate filter and gain updates on the voice timeline.
use super::{NoiseVoice, VoiceContext};
use crate::control_ramp::Ramp;
use crate::noise::color::NoiseChunkParams;
use crate::voice_filter::Tuning;
use crate::wavetable::lfo_value;
use oxitone_dsp::biquad::{resonance_q, BiquadKind};
use oxitone_dsp::envelope::AdsrStage;

/// Everything that is evaluated once per tick, at one moment of the voice timeline.
struct Controls {
    low_cut: Option<Tuning>,
    filter: Option<Tuning>,
    gains: [f64; 3],
}

impl NoiseVoice {
    fn tick_length(&self, ctx: &VoiceContext<'_>) -> usize {
        let chunk = self.motion.control_frames(ctx.motion);
        if ctx.filter_env_amount != 0.0 && self.filter_env.stage() == AdsrStage::Attack {
            chunk.min(8)
        } else {
            chunk
        }
    }

    /// Filter and gains `ahead` frames from now; smoothed parameters are read at `frame`.
    fn controls(&self, ctx: &VoiceContext<'_>, frame: usize, ahead: usize) -> Controls {
        let nyquist_guard = (ctx.sample_rate * 0.45).max(100.0);
        let base_cutoff = self
            .motion
            .cutoff(ctx.motion, f64::from(ctx.cutoff_curve[frame]), ahead);
        let [wander, level, balance] = self.motion.drift(ctx.motion, ahead);
        let lfo = lfo_value(ctx.lfo_shape, self.lfo_phase + ctx.lfo_inc * ahead as f64);
        let semitones = f64::from(self.filter_env.level_after(ahead as u32))
            * ctx.filter_env_amount
            + (self.glide.pitch_after(ahead as f64) - 60.0) * ctx.key_track
            + lfo * ctx.lfo_cutoff
            + wander;
        let cutoff = (base_cutoff * 2.0f64.powf(semitones / 12.0)).clamp(20.0, nyquist_guard);
        let q = resonance_q(f64::from(ctx.resonance_curve[frame]));
        let low_cut = f64::from(ctx.low_cut_curve[frame]);
        let pan = (lfo * ctx.lfo_pan + balance).clamp(-1.0, 1.0);
        Controls {
            low_cut: (low_cut > 0.).then(|| {
                Tuning::new(
                    BiquadKind::Highpass,
                    ctx.sample_rate,
                    low_cut.max(10.0).min(nyquist_guard),
                    std::f64::consts::FRAC_1_SQRT_2,
                )
            }),
            filter: ctx
                .filter_kind
                .map(|kind| Tuning::new(kind, ctx.sample_rate, cutoff, q)),
            gains: [
                (1.0 + lfo * ctx.lfo_level + level).clamp(0.0, 2.0),
                1.0 - pan.max(0.0),
                1.0 + pan.min(0.0),
            ],
        }
    }

    /// Begin a tick at `frame`: evaluate its end and glide there from the current values.
    pub(super) fn begin_tick(&mut self, ctx: &VoiceContext<'_>, frame: usize) {
        self.chunk_params = NoiseChunkParams::new(
            ctx.color,
            f64::from(ctx.density_curve[frame]),
            f64::from(ctx.width_curve[frame]),
            ctx.sample_rate,
        );
        if std::mem::take(&mut self.fresh) {
            let now = self.controls(ctx, frame, 0);
            self.low_cut.snap(now.low_cut);
            self.filter.snap(now.filter);
            self.gains = now.gains.map(Ramp::fixed);
        }
        let length = self.tick_length(ctx);
        let end = self.controls(ctx, frame, length);
        let left = self.tick.left();
        self.tick.begin(length);
        self.low_cut.aim(left, end.low_cut);
        self.filter.aim(left, end.filter);
        for (ramp, gain) in self.gains.iter_mut().zip(end.gains) {
            ramp.aim(left, gain);
        }
        self.tune_filters(1.);
    }

    /// Tune the filters for the frame with the share `left` of the tick to go. Kept out of
    /// the render loop, which only calls this while a filter moves.
    #[inline(never)]
    pub(super) fn tune_filters(&mut self, left: f64) {
        self.low_cut
            .tune(left, [&mut self.low_cut_l, &mut self.low_cut_r]);
        self.filter
            .tune(left, [&mut self.filter_l, &mut self.filter_r]);
    }
}
