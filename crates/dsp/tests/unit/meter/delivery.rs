use super::*;

fn peak(meter: &mut DeliveryPeakMeter, input: &[f32], block: usize) -> f64 {
    for chunk in input.chunks(block) {
        meter.add_block(chunk);
    }
    meter.finish_channel()
}

#[test]
fn impulse_matches_the_delivery_filter_at_all_fractional_offsets() {
    // Independent unit-impulse observations at 48 -> 192 kHz, filter_size=48,
    // cutoff=1, filter_type=kaiser, kaiser_beta=12, double input and output.
    for (p, expected) in [0.8997553136603744, 0.6350343771727927, 0.29842627307094177]
        .into_iter()
        .enumerate()
    {
        assert!((tap(23, p + 1) - expected).abs() < 1e-13);
        for i in 0..TAPS {
            assert!((tap(i, p + 1) - tap(TAPS - 1 - i, 3 - p)).abs() < 1e-13);
        }
    }
}

#[test]
fn folded_kaiser_matches_direct_convolution() {
    let bank = PhaseBank::<{ TAPS / 2 }>::new(tap);
    for start in 0..=TAPS {
        let x = std::array::from_fn::<_, TAPS, _>(|i| {
            if i < start {
                0.
            } else {
                (i as f64 * 0.137).cos()
            }
        });
        let direct = |p| {
            x.iter()
                .enumerate()
                .map(|(i, v)| v * tap(i, p))
                .sum::<f64>()
                .abs()
        };
        let [sample, midpoint, quarters] = bank.maxima(&x);
        assert_eq!(sample, x[TAPS / 2 - 1].abs());
        assert!((midpoint - direct(2)).abs() < 3e-15);
        assert!((quarters - direct(1).max(direct(3))).abs() < 3e-15);
    }
}

#[test]
fn either_reconstruction_can_determine_the_peak() {
    let mut meter = DeliveryPeakMeter::new();
    // For the pair, the cascaded interpolators see the higher peak. On the
    // finite fs/4 burst the Kaiser delivery filter sees the higher peak.
    let pair = [0.88, 0.88];
    let burst = [0.55, 0.55, -0.55, -0.55].repeat(15);
    assert!((peak(&mut meter, &pair, 1) - 1.1189486).abs() < 1e-6);
    assert!((peak(&mut meter, &burst, 17) - 0.78651333).abs() < 1e-7);
    assert_eq!(meter.finish_channel(), 0.);
    assert_eq!(peak(&mut meter, &[0.; 300], 3), 0.);
    assert_eq!(peak(&mut meter, &[-0.75], 1), 0.75);
}

#[test]
fn chunking_and_final_fir_history_are_independent_of_the_preceding_channel() {
    let mut meter = DeliveryPeakMeter::new();
    let mut pcm = vec![0.; 2047];
    pcm.extend([0.55, 0.55, -0.55, -0.55].repeat(15));
    let expected = peak(&mut meter, &pcm, pcm.len());
    for n in [1, 2, 47, 48, 72, 128, 255, 256, 257, 1024] {
        assert_eq!(peak(&mut meter, &[1.25], n), 1.25);
        assert_eq!(peak(&mut meter, &pcm, n), expected);
        assert_eq!(peak(&mut meter, &[0.], n), 0.);
    }
}

#[test]
fn delivery_and_mixer_reconstruction_preserve_peaks_above_float32() {
    let mut meter = DeliveryPeakMeter::new();
    let input = [0.9 * f32::MAX; 2];
    let mut reference = TruePeakChannel::new(2);
    reference.add_block(&input);
    let actual = peak(&mut meter, &input, 1);
    assert!(actual.is_finite() && actual > f64::from(f32::MAX));
    assert_eq!(actual, reference.flushed_true_peak());
}
