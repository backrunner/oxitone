use super::Wavetable;
use core::f64::consts::TAU;

#[inline(always)]
fn advance_phase(phase: f64, inc: f64) -> f64 {
    let next = phase + inc;
    if next >= 0.0 && next < 1.0 {
        next
    } else if next >= 1.0 && next < 2.0 {
        next - 1.0
    } else {
        let wrapped = next.rem_euclid(1.0);
        if wrapped == 1. {
            0.
        } else {
            wrapped
        }
    }
}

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
        let ta = table.level_table(self.level);
        let pos = phase * table.table_len as f64;
        let i = pos as usize;
        let frac = (pos - i as f64) as f32;
        let base = ta[i] + (ta[i + 1] - ta[i]) * frac;
        if position == 0.0 {
            return base;
        }
        let position = position.clamp(0., 1.);
        let tb = target.level_table(self.level);
        let other = tb[i] + (tb[i + 1] - tb[i]) * frac;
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
        let read = |p| self.read_blend_at(table, target, position, p);
        let second = |p| Self::warp(p, stages[1], read);
        let out = Self::warp(u, stages[0], second);
        self.phase = advance_phase(self.phase, phase_inc);
        out
    }

    #[inline(always)]
    fn warp(u: f64, (mode, amount): (usize, f32), read: impl Fn(f64) -> f32) -> f32 {
        if mode == 0 || amount == 0. {
            return read(u);
        }
        let a = amount.clamp(0., 1.) as f64;
        let warped = match mode {
            1 => advance_phase(u, a * (TAU * u).sin() * 0.15),
            2 => {
                let pivot = 0.5 - 0.45 * a;
                let w = if u < pivot {
                    u * 0.5 / pivot
                } else {
                    0.5 + (u - pivot) * 0.5 / (1. - pivot)
                };
                advance_phase(w, 0.0)
            }
            // Integer harmonic sync with continuous crossfade: no moving wrap discontinuity.
            3 => (u * (1. + (a * 7.).floor())).rem_euclid(1.),
            _ => u,
        };
        let first = read(warped);
        if mode == 3 {
            let p2 = (u * (2. + (a * 7.).floor())).rem_euclid(1.);
            let next = read(p2);
            first + (next - first) * (a * 7.).fract() as f32
        } else {
            first
        }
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

    /// Linear-interpolated read at the prepared level using a precomputed phase increment. RT-safe.
    #[inline(always)]
    pub fn next_with_inc(&mut self, table: &Wavetable, phase_inc: f64) -> f32 {
        let t = table.level_table(self.level);
        let pos = self.phase * table.table_len as f64;
        let i = pos as usize;
        let frac = (pos - i as f64) as f32;
        let out = t[i] + (t[i + 1] - t[i]) * frac;
        self.phase = advance_phase(self.phase, phase_inc);
        out
    }

    /// Linear-interpolated read at the prepared level. RT-safe.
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
