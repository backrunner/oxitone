use super::*;

#[test]
fn peak_and_rms_of_known_block() {
    let buf = [0.5f32, -0.5, 0.5, -0.5];
    assert_eq!(peak(&buf), 0.5);
    assert!((rms(&buf) - 0.5).abs() < 1e-7);
}

#[test]
fn accumulator_matches_single_shot() {
    let a = [0.25f32; 128];
    let b = [-0.75f32; 128];
    let mut m = Meter::new();
    m.add_block(&a);
    m.add_block(&b);
    let expect = (((0.25f64 * 0.25 + 0.75 * 0.75) / 2.0) as f32).sqrt();
    assert!((m.rms() - expect).abs() < 1e-6);
    assert_eq!(m.peak(), 0.75);
    assert_eq!(m.frames(), 256);
    m.reset();
    assert_eq!(m.rms(), 0.0);
}

#[test]
fn k_weighting_matches_both_bs1770_tables_at_48k() {
    let reference = [
        BiquadCoeffs {
            b0: 1.53512485958697,
            b1: -2.69169618940638,
            b2: 1.19839281085285,
            a1: -1.69065929318241,
            a2: 0.73248077421585,
        },
        BiquadCoeffs {
            b0: 1.,
            b1: -2.,
            b2: 1.,
            a1: -1.99004745483398,
            a2: 0.99007225036621,
        },
    ];
    for (mut actual, coefficients) in k_weighting(48000).into_iter().zip(reference) {
        let mut expected = BiquadF64::new(coefficients);
        for n in 0..4096 {
            let x = if n == 0 { 1. } else { 0. };
            assert!((actual.next(x) - expected.next(x)).abs() < 1e-8);
        }
    }
}

#[test]
fn integrated_gate_keeps_the_absolute_floor_after_relative_gating() {
    let hop = |lufs: f64| 10f64.powf((lufs + 0.691) / 10.);
    let mut hops = vec![hop(-69.); 20];
    hops.extend([hop(-74.); 20]);
    let level = integrated_lufs(&hops, 1);
    assert!((-69.1..=-69.).contains(&level), "{level}");
    assert_eq!(integrated_lufs(&[0.; 4], 1), f64::NEG_INFINITY);
    assert_eq!(integrated_lufs(&[1.; 3], 1), f64::NEG_INFINITY);
}
