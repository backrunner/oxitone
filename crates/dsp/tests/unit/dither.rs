use super::*;

#[test]
fn same_seed_is_byte_identical() {
    let input: Vec<f32> = (0..1024).map(|i| (i as f32 * 0.001).sin() * 0.8).collect();
    let mut a = input.clone();
    let mut b = input.clone();
    TpdfDither::new(42).process(&mut a, 16);
    TpdfDither::new(42).process(&mut b, 16);
    assert_eq!(a, b);
    let mut c = input;
    TpdfDither::new(43).process(&mut c, 16);
    assert_ne!(a, c);
}

#[test]
fn noise_rms_is_about_half_lsb_on_silence() {
    let mut buf = vec![0.0f32; 1 << 16];
    let lsb = TpdfDither::lsb(16);
    TpdfDither::new(7).process(&mut buf, 16);
    let rms = (buf.iter().map(|&x| x * x).sum::<f32>() / buf.len() as f32).sqrt();
    assert!(
        rms > 0.35 * lsb && rms < 0.65 * lsb,
        "rms {rms} vs lsb {lsb}"
    );
}

#[test]
fn dither_linearizes_dc() {
    let mut buf = vec![0.3f32; 1 << 16];
    let lsb = TpdfDither::lsb(16);
    TpdfDither::new(9).process(&mut buf, 16);
    let mean = buf.iter().map(|&x| f64::from(x)).sum::<f64>() / buf.len() as f64;
    assert!((mean - 0.3).abs() < f64::from(lsb) / 4.0, "mean {mean}");
}

#[test]
fn output_stays_on_grid_and_in_range() {
    let mut buf = vec![1.5f32, -1.5, 0.999_999, -0.999_999];
    let lsb = TpdfDither::lsb(16);
    TpdfDither::new(1).process(&mut buf, 16);
    for &x in &buf {
        assert!((-1.0..=1.0 - lsb).contains(&x));
        assert!((x / lsb).fract().abs() < 1e-3);
    }
}

#[test]
fn integer_output_rounds_half_steps_away_from_zero_and_clips_only_at_the_rails() {
    for bits in [16, 24] {
        let scale = 1_i32 << (bits - 1);
        let lsb = TpdfDither::lsb(bits);
        let input = [-1.5, -1.0, -lsb * 0.5, 0.0, lsb * 0.5, 1.0, 1.5];
        let quantized = input.map(|sample| {
            if bits == 16 {
                i32::from(quantize_i16(sample, None))
            } else {
                quantize_i24(sample, None)
            }
        });
        assert_eq!(quantized, [-scale, -scale, -1, 0, 1, scale - 1, scale - 1]);

        let mut signal = input;
        TpdfDither::new(77).process(&mut signal, bits);
        let mut dither = TpdfDither::new(77);
        for (value, expected) in input.into_iter().zip(signal) {
            let pcm = if bits == 16 {
                i32::from(quantize_i16(value, Some(&mut dither)))
            } else {
                quantize_i24(value, Some(&mut dither))
            };
            assert_eq!(pcm as f32 * lsb, expected);
        }
    }
}
