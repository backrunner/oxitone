//! Filter frequency/phase evaluation helpers shared with preview response plots.
use crate::{plugin::plot::dispatch::Input, plugin::plot::response_view::response_db};
use oxitone_dsp::biquad::{design, BiquadKind};

pub fn allpass_phase(p: &Input<'_>, hz: f64) -> f64 {
    let cutoff = p.v("cutoffHz");
    let c = design(
        BiquadKind::Allpass,
        p.sample_rate,
        cutoff,
        p.v("resonance"),
        0.,
    );
    let w = std::f64::consts::TAU * hz / p.sample_rate;
    let (sw, cw) = w.sin_cos();
    let (s2w, c2w) = (2. * w).sin_cos();
    let (nr, ni) = (c.b0 + c.b1 * cw + c.b2 * c2w, -(c.b1 * sw + c.b2 * s2w));
    let (dr, di) = (1. + c.a1 * cw + c.a2 * c2w, -(c.a1 * sw + c.a2 * s2w));
    let re = nr * dr + ni * di;
    let im = ni * dr - nr * di;
    let mut ph = im.atan2(re);
    if ph > 0. && (re < 0. || hz >= cutoff * 0.5) {
        ph -= std::f64::consts::TAU;
    }
    (-ph.min(0.) / std::f64::consts::TAU).clamp(0., 1.)
}

pub fn filter_db(p: &Input<'_>, hz: f64) -> f64 {
    match p.id() {
        "oxitone.convolver" => {
            (if p.v("lowpassHz") >= 19999.99 {
                0.
            } else {
                one_pole_db(
                    hz,
                    p.v("lowpassHz").min(p.sample_rate * 0.45),
                    p.sample_rate,
                    false,
                )
            }) + if p.v("highpassHz") <= 20.0001 {
                0.
            } else {
                one_pole_db(hz, p.v("highpassHz"), p.sample_rate, true)
            } + p.v("outputDb")
        }
        "oxitone.nonlinear-filter" => {
            let rate = p.sample_rate * 2.;
            let t = (std::f64::consts::PI * hz / rate).tan()
                / (std::f64::consts::PI * p.v("cutoffHz").min(rate * 0.225) / rate).tan();
            let k = 2. - 1.94 * p.v("resonance");
            let numerator = match p.v("mode") as u8 {
                1 => t * t,
                2 => t,
                3 => (1. - t * t).abs(),
                _ => 1.,
            };
            let magnitude = numerator / ((1. - t * t).powi(2) + (k * t).powi(2)).sqrt().max(1e-20);
            20. * magnitude.max(1e-12).log10() + p.v("driveDb") + p.v("outputDb")
        }
        "oxitone.de-esser" => {
            let c = design(
                BiquadKind::Bandpass,
                p.sample_rate,
                p.v("frequencyHz"),
                p.v("q"),
                0.,
            );
            if p.v("listen") >= 0.5 {
                response_db(c, hz, p.sample_rate)
            } else if p.v("mode") >= 0.5 {
                -p.v("maxReductionDb")
            } else {
                let w = std::f64::consts::TAU * hz / p.sample_rate;
                let (sw, cw) = w.sin_cos();
                let (s2w, c2w) = (2. * w).sin_cos();
                let (nr, ni) = (c.b0 + c.b1 * cw + c.b2 * c2w, -(c.b1 * sw + c.b2 * s2w));
                let (dr, di) = (1. + c.a1 * cw + c.a2 * c2w, -(c.a1 * sw + c.a2 * s2w));
                let k = 1. - 10f64.powf(-p.v("maxReductionDb") / 20.);
                let (er, ei) = (dr - k * nr, di - k * ni);
                let mag2 = (er * er + ei * ei) / (dr * dr + di * di).max(1e-30);
                10. * mag2.max(1e-12).log10()
            }
        }
        _ => {
            let kind = [
                BiquadKind::Lowpass,
                BiquadKind::Highpass,
                BiquadKind::Bandpass,
                BiquadKind::Notch,
                BiquadKind::Allpass,
            ][(p.v("mode") as usize).min(4)];
            let stages = if p.v("slope") >= 0.5 { 2. } else { 1. };
            stages
                * response_db(
                    design(kind, p.sample_rate, p.v("cutoffHz"), p.v("resonance"), 0.),
                    hz,
                    p.sample_rate,
                )
        }
    }
}

pub fn one_pole_db(hz: f64, cutoff: f64, rate: f64, highpass: bool) -> f64 {
    let r = (-std::f64::consts::TAU * cutoff / rate).exp();
    let cos = (std::f64::consts::TAU * hz / rate).cos();
    let numerator = if highpass {
        r * r * (2. - 2. * cos)
    } else {
        (1. - r).powi(2)
    };
    10. * (numerator / (1. + r * r - 2. * r * cos).max(1e-20))
        .max(1e-12)
        .log10()
}
