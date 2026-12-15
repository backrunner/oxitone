//! Spectra for the second set of eight-frame factory banks. Each curve describes
//! one period, so even the metallic families track the played fundamental.
use std::f64::consts::{PI, TAU};

pub(super) fn partial(bank: usize, harmonic: usize, t: f64) -> (f64, f64) {
    let h = harmonic as f64;
    let odd = if harmonic % 2 == 1 { 1. } else { 0. };
    let lobe = |center: f64, width: f64| (-((h - center) / width).powi(2)).exp();
    let polar = |amp: f64, theta: f64| (amp * theta.cos(), amp * theta.sin());
    let fundamental = if harmonic == 1 { 1. } else { 0. };
    match bank {
        // Felt tine: a smooth core with a high strike rail that can decay independently.
        13 => polar(
            0.7 * fundamental
                + 0.25 * lobe(2., 0.42)
                + (0.045 + 0.35 * t) * lobe(6. + 3. * t, 0.82),
            0.4 * t * h,
        ),
        // Free reed: grow the even ranks around a nasal resonance.
        14 => polar(
            (0.3 + 0.5 * odd + 0.53 * t * (1. - odd)) / h.powf(1.29)
                + 0.18 * lobe(4. + t * 4., 1.5),
            0.6 * (h * 1.9).sin(),
        ),
        // Clav wire: move two pickup nulls in opposite directions.
        15 => polar(
            ((PI * h * (0.23 + 0.24 * t)).sin() * (PI * h * (0.45 - 0.26 * t)).sin()) / h.powf(0.9),
            0.48 * (h * 0.8).cos(),
        ),
        // Stopped wood pipe: odd harmonics with a controllable air column.
        16 => (
            odd * (0.84 / h.powf(2.3 - 1.2 * t) + 0.25 * t * lobe(5., 1.)),
            0.09 * lobe(2., 0.5),
        ),
        // Velvet sub: hold the root constant and introduce only the first few harmonics.
        17 => (
            match harmonic {
                1 => 0.78,
                2 => 0.35 * t,
                3 => 0.22 * t * t,
                5 => 0.1 * t * t * t,
                _ => 0.,
            },
            0.,
        ),
        // Hollow tube: slide a narrow notch through odd-biased harmonics.
        18 => polar(
            (0.36 + odd * 0.48) * (1. - 0.97 * lobe(3. + 9. * t, 1.1)) / h.powf(0.88),
            (h * 0.71 + t * 4.).sin(),
        ),
        // Iron comb: moving pairs of reflected metallic bands.
        19 => polar(
            0.48 * fundamental
                + 0.36
                    * (h * PI * (0.42 + 0.14 * t)).cos().powi(8)
                    * (lobe(10. + 17. * t, 7.) + 0.65 * lobe(47. - 15. * t, 9.)),
            (h * 2.53).sin() * 1.7,
        ),
        // Snarl: a shifting low resonance and an upper row of teeth.
        20 => (
            0.36 * fundamental
                + 0.35 * lobe(3. + t * 5., 1.8)
                + 0.25 * odd * lobe(24. - 12. * t, 3.1),
            0.2 * lobe(9. + t * 19., 2.4) * (h * 1.5).sin(),
        ),
        // Laser sync: a bright harmonic sweeps upward between sidebands.
        21 => polar(
            0.44 / h.powf(1.45) + 0.5 * lobe(2. + t * 16., 1.3) + 0.18 * lobe(4. + t * 32., 2.),
            (h - 2. - t * 16.).atan(),
        ),
        // Pin bell: isolated upper ranks, each with its own phase.
        22 => polar(
            0.63 * fundamental
                + 0.28 * lobe(4., 0.4)
                + (0.07 + 0.38 * t) * lobe(9., 0.46)
                + 0.18 * t * lobe(15., 0.58)
                + 0.14 * (1. - t) * lobe(6., 0.5),
            h * 2.4,
        ),
        // Nylon pick: pluck location plus excitation roll-off.
        23 => ((h * PI * (0.12 + 0.34 * t)).sin() / h.powf(1.45), 0.),
        // Brass fan: first formant opens as the saw becomes more brilliant.
        24 => polar(
            0.7 / h.powf(1.65 - 0.61 * t) + (0.1 + t * 0.18) * lobe(2. + 5. * t, 2.),
            0.6 * lobe(2. + 5. * t, 2.8),
        ),
        // Silk string: bowed partials dispersed in phase around a body resonance.
        25 => polar(
            (0.68 + 0.24 * lobe(6., 2.7)) / h.powf(1.27 - 0.33 * t),
            t * 1.6 * (h * 2.31).cos(),
        ),
        // Air choir: three staggered, breathy peaks against a quiet floor.
        26 => polar(
            0.48 / h.powf(1.6)
                + 0.25 * lobe(2. + t * 3., 0.9)
                + 0.16 * lobe(9. - t * 2., 1.3)
                + 0.09 * lobe(16. + 4. * t, 3.),
            (h * h * 0.71).sin(),
        ),
        // Prism: octave and fifth ladders.
        27 => polar(
            match harmonic {
                1 => 0.55,
                2 | 4 | 8 | 16 | 32 => 0.42 * (1. - 0.86 * t) / h.powf(0.33),
                3 | 6 | 12 | 24 | 48 => 0.45 * (0.14 + t) / h.powf(0.32),
                _ => 0.,
            },
            TAU * h * 0.065 * t,
        ),
        // Staircase: quantized sine images around a sweeping step count.
        28 => {
            let steps = 4. + t * 14.;
            let distance = h - (h / steps).round() * steps;
            (
                0.74 * (lobe(1., 0.5) + (-((distance.abs() - 1.) / 0.55).powi(2)).exp())
                    / h.powf(0.83),
                0.,
            )
        }
        _ => unreachable!("unknown factory bank"),
    }
}
