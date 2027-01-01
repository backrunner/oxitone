use super::*;

#[test]
fn forward_matches_the_direct_transform() {
    let fft = Fft::new(64);
    let input: Vec<(f64, f64)> = (0..64)
        .map(|i| ((i as f64 * 1.7).sin(), (i as f64 * 0.9).cos() * 0.5))
        .collect();
    let mut output = input.clone();
    fft.forward(&mut output);
    for (k, &(re, im)) in output.iter().enumerate() {
        let (mut x, mut y) = (0., 0.);
        for (i, &(a, b)) in input.iter().enumerate() {
            let (s, c) = (-TAU * (i * k % 64) as f64 / 64.).sin_cos();
            x += a * c - b * s;
            y += a * s + b * c;
        }
        assert!((x - re).abs() < 1e-12 && (y - im).abs() < 1e-12, "bin {k}");
    }
}

#[test]
fn series_sums_sines_and_cosines_up_to_the_nyquist_bin() {
    let fft = Fft::new(2048);
    let partials: Vec<(f64, f64)> = (1..=1024)
        .map(|h| ((h as f64 * 0.37).sin() / h as f64, 0.3 / h as f64))
        .collect();
    let cycle = fft.series(&partials);
    for i in [0, 1, 511, 1024, 2047] {
        let exact: f64 = partials
            .iter()
            .enumerate()
            .map(|(h, (s, c))| {
                let (sin, cos) = (TAU * ((h + 1) * i % 2048) as f64 / 2048.).sin_cos();
                s * sin + c * cos
            })
            .sum();
        assert!((cycle[i] - exact).abs() < 1e-12, "sample {i}");
    }
    assert_eq!(fft.series(&[]), vec![0.; 2048]);
}
