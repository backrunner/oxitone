//! The strip, send sliders and pointer gestures use the same audio taper.
//! Leave headroom above unity and allocate fine travel to everyday mix levels.
const CEILING: f64 = 6.020599913279624;
const TICKS: [(f64, f64); 7] = [
    (-60., 0.01),
    (-42., 0.10),
    (-24., 0.25),
    (-12., 0.45),
    (-6., 0.60),
    (0., 0.80),
    (CEILING, 1.),
];

fn interpolate(value: f64, inverse: bool) -> f64 {
    let pair = |(a, b)| if inverse { (b, a) } else { (a, b) };
    for stops in TICKS.windows(2) {
        let (a, lo) = pair(stops[0]);
        let (b, hi) = pair(stops[1]);
        if value <= b {
            return lo + (hi - lo) * ((value - a) / (b - a)).clamp(0., 1.);
        }
    }
    pair(TICKS[TICKS.len() - 1]).1
}

/// Measured from the bottom, 0 = closed, 1 = +6.02 dB.
pub fn fraction(db: f64) -> f64 {
    if db < TICKS[0].0 {
        return TICKS[0].1 * 10_f64.powf((db - TICKS[0].0) / 20.);
    }
    interpolate(db, false)
}
pub fn position(gain: f64) -> f64 {
    fraction(20. * gain.max(0.).log10())
}
pub fn gain(position: f64) -> f64 {
    if position <= TICKS[0].1 {
        // The last part of the throw fades linearly from -60 dB to silence.
        position.max(0.) / TICKS[0].1 * 0.001
    } else {
        10_f64.powf(interpolate(position, true) / 20.).min(2.)
    }
}

/// Sends use the same curve stretched to the full rail, with unity at its end.
pub fn send_position(ratio: f64) -> f64 {
    (position(ratio) / position(1.)).min(1.)
}
pub fn send_gain(fraction: f64) -> f64 {
    gain(fraction.clamp(0., 1.) * position(1.)).min(1.)
}

pub const TOP: f32 = 17.;
pub fn travel(height: f32) -> f32 {
    (height - TOP - 10.).max(1.)
}

#[cfg(test)]
#[path = "../../../tests/unit/mixer/strip/scale.rs"]
mod tests;
