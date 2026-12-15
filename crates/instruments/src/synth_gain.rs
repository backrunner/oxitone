//! Shared control smoothing for polyphonic synthesizers and sample instruments.
use oxitone_dsp::gain_pan::{stereo_balance_gains, OnePoleSmoother};

/// A voice can tick at any frame in this segment. Store the actual curve once
/// per instrument, without looking ahead to the end of a host-dependent chunk.
pub(crate) fn fill_curve(control: &mut OnePoleSmoother, curve: &mut [f32]) {
    if control.is_settled() {
        curve.fill(control.value());
    } else {
        for x in curve {
            *x = control.next_sample();
        }
    }
}

/// Per-sample stereo balance, unity at center. A stationary fader needs no
/// per-sample smoother or branches.
pub(crate) fn apply_output(
    level: &mut OnePoleSmoother,
    pan: &mut OnePoleSmoother,
    left: &mut [f32],
    right: &mut [f32],
) {
    if pan.is_settled() && level.is_settled() {
        let l = level.value() * (1. - pan.value().max(0.));
        let r = level.value() * (1. + pan.value().min(0.));
        for (a, b) in left.iter_mut().zip(right) {
            *a *= l;
            *b *= r;
        }
    } else {
        for (a, b) in left.iter_mut().zip(right) {
            let gain = level.next_sample();
            let p = pan.next_sample();
            *a *= gain * (1. - p.max(0.));
            *b *= gain * (1. + p.min(0.));
        }
    }
}

/// Unity-center equal-power stereo balance output stage for sample instruments.
pub(crate) fn apply_stereo_balance_output(
    level: &mut OnePoleSmoother,
    pan: &mut OnePoleSmoother,
    left: &mut [f32],
    right: &mut [f32],
) {
    if level.is_settled() && pan.is_settled() {
        let gain = level.value();
        let (gl, gr) = stereo_balance_gains(pan.value());
        let (gain_l, gain_r) = (gain * gl, gain * gr);
        for (l, r) in left.iter_mut().zip(right) {
            *l *= gain_l;
            *r *= gain_r;
        }
    } else {
        for (l, r) in left.iter_mut().zip(right) {
            let gain = level.next_sample();
            let (gl, gr) = stereo_balance_gains(pan.next_sample());
            *l *= gain * gl;
            *r *= gain * gr;
        }
    }
}
