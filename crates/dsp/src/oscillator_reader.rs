use super::warp::{advance_phase, output_skew, uses_skew, warp};
use super::Wavetable;

/// Wavetable playback state. `prepare` picks the mip level; `next` only
/// reads the preselected table. RT-safe.
pub struct WavetableReader {
    phase: f64,
    pub(super) level: usize,
}

impl WavetableReader {
    pub fn phase(&self) -> f64 {
        self.phase
    }

    #[inline(always)]
    fn read_blend_at(
        &self,
        table: &Wavetable,
        target: &Wavetable,
        position: f32,
        phase: f64,
    ) -> f32 {
        let pos = phase * table.table_len as f64;
        let i = pos as usize;
        let frac = (pos - i as f64) as f32;
        let base = table.cycle(self.level).read(i, frac);
        if position == 0.0 {
            return base;
        }
        let position = position.clamp(0., 1.);
        let other = target.cycle(self.level).read(i, frac);
        base + (other - base) * position
    }

    /// Read a bounded phase-distorted cycle at a conservatively selected mip.
    /// The caller selects a mip using the warp's maximum slope and FM bandwidth.
    #[inline]
    pub fn next_warped(
        &mut self,
        table: &Wavetable,
        target: &Wavetable,
        position: f32,
        freq_hz: f64,
        mode: usize,
        amount: f32,
        phase_mod: f64,
    ) -> f32 {
        self.next_warped_with_inc(
            table,
            target,
            position,
            freq_hz / table.sample_rate,
            mode,
            amount,
            phase_mod,
        )
    }

    /// Same as `next_warped`, accepting a precomputed `phase_inc = freq_hz / sample_rate`.
    #[inline]
    pub fn next_warped_with_inc(
        &mut self,
        table: &Wavetable,
        target: &Wavetable,
        position: f32,
        phase_inc: f64,
        mode: usize,
        amount: f32,
        phase_mod: f64,
    ) -> f32 {
        if (mode == 0 || amount == 0.) && phase_mod == 0. {
            return self.next_blend_with_inc(table, target, position, phase_inc);
        }
        self.next_chain(
            table,
            target,
            position,
            phase_inc,
            [(mode, amount), (0, 0.)],
            phase_mod,
        )
    }

    /// Compose two phase maps. Fractional sync crossfades adjacent integer
    /// ratios independently at either stage, advancing the reader only once.
    #[inline]
    pub fn next_chain(
        &mut self,
        table: &Wavetable,
        target: &Wavetable,
        position: f32,
        phase_inc: f64,
        stages: [(usize, f32); 2],
        phase_mod: f64,
    ) -> f32 {
        let u = advance_phase(self.phase, phase_mod);
        let skew = if stages.iter().any(|&stage| uses_skew(stage)) {
            let [base, other] = [table, target].map(|t| t.cycle(self.level).skew());
            base + (other - base) * position.clamp(0., 1.)
        } else {
            0.
        };
        let read = |p, _| self.read_blend_at(table, target, position, p);
        let second = |p, rate| warp(p, rate, stages[1], skew, read);
        let out = warp(
            u,
            phase_inc,
            stages[0],
            output_skew(stages[1], skew),
            second,
        );
        self.phase = advance_phase(self.phase, phase_inc);
        out
    }

    pub fn new() -> Self {
        Self {
            phase: 0.0,
            level: 0,
        }
    }

    /// Control-rate mip selection (per note-on / per block). Not per sample.
    pub fn prepare(&mut self, table: &Wavetable, freq_hz: f64) {
        // Vibrato and small glides usually stay in the current band.
        let nyquist = table.sample_rate * 0.5;
        if self.level < table.level_count()
            && table.level_harmonics(self.level) as f64 * freq_hz < nyquist
            && (self.level == 0
                || table.level_harmonics(self.level - 1) as f64 * freq_hz >= nyquist)
        {
            return;
        }
        self.level = table.select_level(freq_hz);
    }

    pub fn set_phase(&mut self, phase: f64) {
        self.phase = advance_phase(0., phase);
    }

    /// Advance phase without reading the wavetable (for silent/skipped oscillator paths).
    #[inline(always)]
    pub fn skip(&mut self, delta_phase: f64) {
        self.phase = advance_phase(self.phase, delta_phase);
    }

    /// Interpolated read at the prepared level using a precomputed phase increment. RT-safe.
    #[inline(always)]
    pub fn next_with_inc(&mut self, table: &Wavetable, phase_inc: f64) -> f32 {
        let pos = self.phase * table.table_len as f64;
        let i = pos as usize;
        let out = table.cycle(self.level).read(i, (pos - i as f64) as f32);
        self.phase = advance_phase(self.phase, phase_inc);
        out
    }

    /// Interpolated read at the prepared level. RT-safe.
    #[inline]
    pub fn next(&mut self, table: &Wavetable, freq_hz: f64) -> f32 {
        self.next_with_inc(table, freq_hz / table.sample_rate)
    }

    /// Same-phase interpolation between two prepared cycles using a precomputed phase increment.
    #[inline(always)]
    pub fn next_blend_with_inc(
        &mut self,
        table: &Wavetable,
        target: &Wavetable,
        position: f32,
        phase_inc: f64,
    ) -> f32 {
        let out = self.read_blend_at(table, target, position, self.phase);
        self.phase = advance_phase(self.phase, phase_inc);
        out
    }

    /// Same-phase interpolation between two prepared cycles; neither table is modified.
    /// Both cycles must use the same table length, mip layout and sample rate.
    /// The zero-position fast path preserves the original reader's exact samples.
    #[inline]
    pub fn next_blend(
        &mut self,
        table: &Wavetable,
        target: &Wavetable,
        position: f32,
        freq_hz: f64,
    ) -> f32 {
        self.next_blend_with_inc(table, target, position, freq_hz / table.sample_rate)
    }

    /// Fill `out` at constant frequency. RT-safe.
    pub fn render(&mut self, table: &Wavetable, freq_hz: f64, out: &mut [f32]) {
        let inc = freq_hz / table.sample_rate;
        for x in out.iter_mut() {
            *x = self.next_with_inc(table, inc);
        }
    }
}

impl Default for WavetableReader {
    fn default() -> Self {
        Self::new()
    }
}
