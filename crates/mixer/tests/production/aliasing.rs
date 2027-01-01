//! Folded harmonics of hard-driven nonlinear effects on a bright tone.
use super::common::*;

/// 7010 Hz repeats exactly in 4800 frames, so each harmonic and each folded image sits
/// on its own 10 Hz bin and a plain DFT separates them without a window.
const TONE: f64 = 7010.;
const PERIOD: usize = 4800;
/// 4x oversampling leaves at most -60 dB here; 2x left -24 to -41 dB.
const LIMIT_DB: f64 = -58.;

/// Level of everything that is not a harmonic of the tone, relative to the harmonics.
fn alias_db(id: &str, params: &[(&str, f64)]) -> f64 {
    let input = sine(TONE, 0.5, 48_000);
    let out = render(configured(id, params).as_mut(), &input, &input, 128);
    let settled = &out[0][48_000 - PERIOD..];
    let mean = settled.iter().map(|x| f64::from(*x)).sum::<f64>() / PERIOD as f64;
    let total = settled
        .iter()
        .map(|x| (f64::from(*x) - mean).powi(2))
        .sum::<f64>()
        / PERIOD as f64;
    let harmonics = (1..)
        .map(|k| TONE * f64::from(k))
        .take_while(|hz| *hz < RATE / 2.)
        .map(|hz| amplitude(settled, hz).powi(2) / 2.)
        .sum::<f64>();
    10. * ((total - harmonics).max(1e-20) / harmonics).log10()
}

#[test]
fn hard_driven_nonlinear_filter_keeps_folded_harmonics_low() {
    for mode in [0., 1., 2., 3.] {
        let level = alias_db(
            "oxitone.nonlinear-filter",
            &[("mode", mode), ("cutoffHz", 18_000.), ("driveDb", 20.)],
        );
        assert!(level < LIMIT_DB, "mode {mode}: {level:.2} dB");
    }
}

#[test]
fn hard_driven_warmth_keeps_folded_harmonics_low() {
    for character in [0., 1., 2.] {
        let level = alias_db(
            "oxitone.warmth",
            &[("character", character), ("driveDb", 18.), ("amount", 1.)],
        );
        assert!(level < LIMIT_DB, "character {character}: {level:.2} dB");
    }
}
