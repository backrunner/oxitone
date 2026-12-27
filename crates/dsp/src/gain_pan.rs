//! Linear gain, equal-power pan, and block-boundary control smoothers.
//! All functions are RT-safe.

/// Equal-weight stereo fold at device and plugin boundaries. Widen the
/// inputs before adding so finite, over-unity samples cannot overflow.
#[inline]
pub fn stereo_to_mono(left: f32, right: f32) -> f32 {
    ((f64::from(left) + f64::from(right)) * 0.5) as f32
}

/// Multiply `buf` by a constant linear gain. RT-safe.
pub fn apply_gain(buf: &mut [f32], gain: f32) {
    for x in buf.iter_mut() {
        *x *= gain;
    }
}

/// Multiply `buf` by a gain ramping linearly from `from` to `to`, reaching
/// `to` on the last sample. RT-safe.
pub fn apply_gain_ramp(buf: &mut [f32], from: f32, to: f32) {
    let len = buf.len();
    if len == 0 {
        return;
    }
    for (i, x) in buf.iter_mut().enumerate() {
        let t = (i as f32 + 1.0) / len as f32;
        *x *= from + (to - from) * t;
    }
}

/// Constant-power pan gains for `pan` in -1 (left)..1 (right).
/// `left² + right² == 1` for any pan. Intended for mono-to-stereo panning. RT-safe.
pub fn equal_power_gains(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) as f64 + 1.0) * core::f64::consts::FRAC_PI_4;
    (angle.cos() as f32, angle.sin() as f32)
}

/// Unity-center stereo balance gains for `balance` in -1 (left)..1 (right).
/// Center (`0.0`) is exact `(1.0, 1.0)` (0 dB attenuation across cascaded
/// stereo hops), while preserving the exact L/R panning ratio of
/// `equal_power_gains` (`el / max(el, er)`). RT-safe.
#[inline]
pub fn stereo_balance_gains(balance: f32) -> (f32, f32) {
    let (el, er) = equal_power_gains(balance);
    let peak = el.max(er);
    (el / peak, er / peak)
}

/// Pan a mono buffer into stereo with the equal-power law. RT-safe.
pub fn pan_mono_to_stereo(input: &[f32], left: &mut [f32], right: &mut [f32], pan: f32) {
    let (gl, gr) = equal_power_gains(pan);
    for ((x, l), r) in input.iter().zip(left.iter_mut()).zip(right.iter_mut()) {
        *l = *x * gl;
        *r = *x * gr;
    }
}

/// One-pole (exponential) gain smoother. The target is updated at block
/// boundaries (control rate); `next`/`process_gain` are RT-safe.
pub struct OnePoleSmoother {
    value: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    /// `time_constant_ms` is the time to cover ~63% of a step.
    pub fn new(sample_rate: f64, time_constant_ms: f64) -> Self {
        let tc = (time_constant_ms.max(0.01)) / 1000.0;
        let coeff = -(-1.0 / (tc * sample_rate)).exp_m1();
        Self {
            value: 0.0,
            target: 0.0,
            coeff,
        }
    }

    /// Set both value and target without smoothing (e.g. on graph swap).
    pub fn snap(&mut self, value: f32) {
        self.value = f64::from(value);
        self.target = f64::from(value);
    }

    /// Block-boundary (control-rate) target update.
    pub fn set_target(&mut self, target: f32) {
        self.target = f64::from(target);
    }

    pub fn value(&self) -> f32 {
        self.value as f32
    }

    /// True once the smoother has reached its target (allows block loops to
    /// hoist constant gains and pan trig out of per-sample hot paths).
    #[inline]
    pub fn is_settled(&self) -> bool {
        self.value == self.target
    }

    /// Advance one sample. Snaps to the target once the residual is below
    /// 1e-5 so the tail never decays into the denormal range. RT-safe.
    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        let d = self.target - self.value;
        if d.abs() < 1e-5 {
            self.value = self.target;
        } else {
            self.value += d * self.coeff;
        }
        self.value as f32
    }

    /// Multiply `buf` by the smoothed gain. RT-safe.
    pub fn process_gain(&mut self, buf: &mut [f32]) {
        for x in buf.iter_mut() {
            *x *= self.next_sample();
        }
    }
}

/// Linear ramp smoother with a fixed sample count per segment.
pub struct LinearSmoother {
    value: f64,
    target: f64,
    step: f64,
    remaining: u32,
}

impl LinearSmoother {
    pub fn new(initial: f32) -> Self {
        Self {
            value: f64::from(initial),
            target: f64::from(initial),
            step: 0.0,
            remaining: 0,
        }
    }

    /// Block-boundary update: ramp to `target` over `ramp_samples` samples.
    pub fn set_target(&mut self, target: f32, ramp_samples: u32) {
        let target = f64::from(target);
        self.target = target;
        if ramp_samples == 0 || self.value == target {
            self.value = target;
            self.step = 0.0;
            self.remaining = 0;
        } else {
            self.step = (target - self.value) / f64::from(ramp_samples);
            self.remaining = ramp_samples;
        }
    }

    pub fn value(&self) -> f32 {
        self.value as f32
    }

    /// True once the linear ramp has completed.
    #[inline]
    pub fn is_settled(&self) -> bool {
        self.remaining == 0
    }

    /// RT-safe. Lands bit-exactly on `target` on the final ramp sample.
    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        if self.remaining > 1 {
            self.value += self.step;
            self.remaining -= 1;
        } else if self.remaining == 1 {
            self.value = self.target;
            self.remaining = 0;
        }
        self.value as f32
    }

    /// Multiply `buf` by the smoothed gain. RT-safe.
    pub fn process_gain(&mut self, buf: &mut [f32]) {
        for x in buf.iter_mut() {
            *x *= self.next_sample();
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/gain_pan.rs"]
mod tests;
