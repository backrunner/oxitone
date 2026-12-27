use super::*;

/// Measure the quantized coefficients used in DSP, after branch normalization.
/// With odd offsets, the mirrored frequency (Fs - f) negates the odd phase.
#[test]
fn effective_half_band_response_covers_each_engine_clock() {
    let taps = half_band_taps();
    assert_eq!(taps.center_up, taps.center_down * 2.);
    for (i, &h) in taps.down_odd.iter().enumerate() {
        assert_eq!(taps.up_odd[i], h * 2.);
        assert_eq!(taps.down_odd[ODD_TAPS - 1 - i], h);
    }
    for rate in [44_100., 48_000., 88_200., 96_000., 176_400., 192_000.] {
        let mut ripple = 0_f64;
        let mut image = 0_f64;
        let mut worst = 0.;
        for hz in (0..=20_000).step_by(5) {
            let angle = std::f64::consts::PI * f64::from(hz) / rate;
            let odd: f64 = taps
                .down_odd
                .iter()
                .enumerate()
                .map(|(j, &tap)| {
                    let offset = (2 * j + 1) as f64 - HALF as f64;
                    f64::from(tap) * (angle * offset).cos()
                })
                .sum();
            let center = f64::from(taps.center_down);
            ripple = ripple.max((40. * (center + odd).log10()).abs());
            let stop = (center - odd).abs();
            if stop > image {
                image = stop;
                worst = rate - f64::from(hz);
            }
        }
        let rejection = -20. * image.log10();
        eprintln!("{rate} Hz half-band round-trip ripple {ripple:.5} dB, rejection {rejection:.3} dB at {worst} Hz");
        assert!(ripple < 0.01);
        assert!(
            rejection >= 70.,
            "{rate} Hz: {rejection:.3} dB at {worst} Hz"
        );
    }
}

#[test]
fn all_interpolation_phases_pass_dc_at_unity() {
    let taps = lowpass_taps();
    assert_eq!(taps[HALF], 0.5);
    for phase in 0..2 {
        let dc: f64 = taps[phase..].iter().step_by(2).sum();
        assert!((dc - 0.5).abs() < 1e-14, "phase {phase}: {dc}");
    }
}

#[test]
fn round_trip_preserves_dc_and_latency() {
    let mut os = Oversampler2x::new(128);
    assert_eq!(os.latency_frames(), 48);
    let input = [0.5f32; 128];
    let band = os.upsample(&input);
    assert_eq!(band.len(), 256);
    let out = os.downsample(128);
    // After the group delay the constant signal is restored.
    assert!((out[96] - 0.5).abs() < 1e-3, "dc {}", out[96]);
}

#[test]
fn sine_round_trip_is_transparent_below_cutoff() {
    let mut os = Oversampler2x::new(512);
    let sr = 48_000.0f64;
    let input: Vec<f32> = (0..512)
        .map(|i| (2.0 * core::f64::consts::PI * 1000.0 * i as f64 / sr).sin() as f32)
        .collect();
    os.upsample(&input);
    let out = os.downsample(512).to_vec();
    let delay = os.latency_frames() as usize;
    let mut max_err = 0.0f32;
    for i in delay..512 {
        max_err = max_err.max((out[i] - input[i - delay]).abs());
    }
    assert!(max_err < 0.02, "max_err {max_err}");
}

#[test]
fn four_x_latency_is_72_frames() {
    let os = Oversampler4x::new(128);
    assert_eq!(os.latency_frames(), 72);
}

#[test]
fn split_phases_match_the_full_fir_through_short_blocks_and_reset() {
    let input: Vec<_> = (0..1543)
        .map(|n| ((n as f64 * 0.41).sin() * (n as f64 * 1.13).cos()) as f32)
        .collect();
    let mut os = Oversampler2x::new(127);
    let mut up = Vec::new();
    let mut down = Vec::new();
    let mut start = 0;
    for frames in [1, 0, 11, 47, 48, 13, 127, 2, 65].into_iter().cycle() {
        let n = frames.min(input.len() - start);
        up.extend_from_slice(os.upsample(&input[start..start + n]));
        down.extend_from_slice(os.downsample(n));
        start += n;
        if start == input.len() {
            break;
        }
    }

    // Independent scalar reference in double precision, including zero history.
    let taps = lowpass_taps();
    let odd_sum: f64 = taps.iter().skip(1).step_by(2).sum();
    let mut signal = [0.0; 2];
    let mut error = [0.0; 2];
    for (stage, actual) in [up.as_slice(), down.as_slice()].into_iter().enumerate() {
        for (n, &observed) in actual.iter().enumerate() {
            let position = if stage == 0 { n } else { n * 2 };
            let mut expected = 0.0;
            for (k, &weight) in taps.iter().enumerate().take(position + 1) {
                let i = position - k;
                let sample = if stage == 1 {
                    up[i]
                } else if i % 2 == 0 {
                    input[i / 2]
                } else {
                    0.0
                };
                let scaled = if k == HALF { 1.0 } else { weight / odd_sum };
                expected += f64::from(sample) * scaled;
            }
            if stage == 1 {
                expected *= 0.5;
            }
            signal[stage] += expected * expected;
            error[stage] += (expected - f64::from(observed)).powi(2);
        }
    }
    for stage in 0..2 {
        let snr = 10.0 * (signal[stage] / error[stage]).log10();
        eprintln!("half-band stage {stage} arithmetic SNR: {snr:.2} dB");
        assert!(snr > 130.0);
    }
    os.reset();
    assert!(os.upsample(&[0.0; 127]).iter().all(|&x| x == 0.0));
    assert!(os.downsample(127).iter().all(|&x| x == 0.0));
}

/// A sine at 5/16 Fs puts the cubic third harmonic at 15/16 Fs. Decimating
/// without a lowpass folds that tone to 1/16 Fs. Both bins are coherent.
#[test]
fn nonlinear_roundtrip_suppresses_the_folded_third_harmonic() {
    let input: Vec<_> = (0..4352)
        .map(|n| {
            let phase = std::f64::consts::TAU * f64::from(n) * 5. / 16.;
            (0.8 * phase.sin()) as f32
        })
        .collect();
    let mut cubic = |samples: &mut [f32]| {
        for x in samples {
            *x = *x * *x * *x;
        }
    };
    let amplitude = |samples: &[f32], bin: f64| {
        let mut re = 0.;
        let mut im = 0.;
        for (i, &x) in samples[256..].iter().enumerate() {
            let phase = std::f64::consts::TAU * i as f64 * bin / 16.;
            re += f64::from(x) * phase.cos();
            im += f64::from(x) * phase.sin();
        }
        re.hypot(im) * 2. / 4096.
    };
    let mut unfiltered = input.clone();
    cubic(&mut unfiltered);
    let reference = amplitude(&unfiltered, 1.);
    assert!((reference - 0.128).abs() < 1e-6);
    let mut two = Oversampler2x::new(input.len());
    let mut four = Oversampler4x::new(input.len());
    for (factor, output) in [
        (2, two.process_roundtrip(&input, &mut cubic)),
        (4, four.process(&input, true, &mut cubic)),
    ] {
        let rejection = 20. * (reference / amplitude(output, 1.)).log10();
        let gain = 20. * (amplitude(output, 5.) / amplitude(&unfiltered, 5.)).log10();
        eprintln!("{factor}x cubic alias rejection: {rejection:.2} dB, fundamental: {gain:.5} dB");
        assert!(rejection >= 70.);
        assert!(gain.abs() < 0.01);
    }
}
