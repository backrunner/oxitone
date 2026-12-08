use super::*;
#[test]
fn hann_fft_finds_a_bin_centered_tone() {
    let audio: Vec<_> = (0..512)
        .map(|i| {
            let v = (std::f64::consts::TAU * 16.0 * i as f64 / 512.0).sin() as f32;
            [v, v]
        })
        .collect();
    let bins = spectrum(&audio);
    assert_eq!(
        bins.iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0
            + 1,
        16
    );
    assert!(bins[15].abs() < 0.1);
}
