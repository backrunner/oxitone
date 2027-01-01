use super::*;

/// Peaks of two partials, 1000.7 Hz and 2.9 times that, in the first frame.
fn two_partials(length: usize) -> Vec<Peak> {
    let pcm: Vec<f64> = (0..length)
        .map(|i| {
            let phase = TAU * 1000.7 * i as f64 / 48_000.;
            0.6 * (phase + 0.4).sin() + 0.06 * (2.9 * phase).sin()
        })
        .collect();
    peaks(&Fft::new(SIZE), &pcm, 48_000., 1000.7)
}

#[test]
fn partials_between_bins_keep_their_pitch_and_level() {
    for length in [2048, 1100] {
        let found = two_partials(length);
        for (peak, (ratio, level)) in found.iter().zip([(1., 0.6), (2.9, 0.06)]) {
            let cents = 1200. * (peak.ratio / ratio).log2();
            println!("{length}: {cents:.4} cents, level {:.5}", peak.amplitude);
            assert!(cents.abs() < 0.1, "{length}: {cents} cents");
            assert!((f64::from(peak.amplitude) / level - 1.).abs() < 0.003);
        }
    }
}

#[test]
fn side_lobes_of_a_short_recording_are_not_partials() {
    let found = two_partials(700);
    for peak in &found[2..] {
        assert!(peak.amplitude < 0.6e-3, "ratio {}", peak.ratio);
    }
}
