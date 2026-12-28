use super::dot;

#[test]
fn fixed_phase_keeps_four_lane_f64_reduction_and_scalar_remainder() {
    // Reconstruct the original indexed reduction independently, including
    // partial rows from the stretched kernels used for downsampling.
    let samples: Vec<f32> = (0..1100)
        .map(|i| ((i * 37 % 257) as f32 - 128.) / 128.)
        .collect();
    let weights: Vec<f64> = (0..samples.len())
        .map(|i| (i as f64 * 0.393).sin() / (1. + i as f64))
        .collect();
    for len in 1..=samples.len() {
        let mut sums = [0_f64; 4];
        for i in 0..len {
            let lane = if i < len / 4 * 4 { i % 4 } else { 0 };
            sums[lane] += f64::from(samples[i]) * weights[i];
        }
        let expected = ((sums[0] + sums[1]) + (sums[2] + sums[3])) as f32;
        assert_eq!(
            dot(&samples[..len], &weights[..len]),
            expected,
            "{len} taps"
        );
    }
    // A single-precision lane would lose the middle term.
    let tiny = 2_f32.powi(-26);
    let mut signal = [0.; 12];
    signal[0] = 1.;
    signal[4] = tiny;
    signal[8] = -1.;
    assert_eq!(dot(&signal, &[1.; 12]), tiny);
    // Even sequential f64 would round this quieter term away. Reducing
    // the first lane before adding the second keeps it.
    let quieter = 2_f32.powi(-60);
    let crossed = [1., quieter, 0., 0., -1., 0., 0., 0.];
    assert_eq!(dot(&crossed, &[1.; 8]), quieter);
}
