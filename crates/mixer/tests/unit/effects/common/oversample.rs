use super::*;

/// Magnitude in dB of the tap set at `hz`, for a 48 kHz base rate (taps run at 96 kHz).
fn response_db(hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, tap) in lowpass_taps().iter().enumerate() {
        let angle = core::f64::consts::TAU * hz / 96_000.0 * i as f64;
        re += tap * angle.cos();
        im += tap * angle.sin();
    }
    20.0 * re.hypot(im).log10()
}

#[test]
fn filter_is_flat_to_20_khz_and_rejects_what_would_fold_below_it() {
    for hz in [100.0, 1_000.0, 10_000.0, 16_000.0, 20_000.0] {
        // One round trip applies the filter twice; also flat at 44.1 kHz (20 kHz = 20000/88200).
        assert!(
            2.0 * response_db(hz).abs() < 0.02,
            "{hz} Hz: {}",
            response_db(hz)
        );
    }
    let response_44_20k = {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, tap) in lowpass_taps().iter().enumerate() {
            let angle = core::f64::consts::TAU * 20_000.0 / 88_200.0 * i as f64;
            re += tap * angle.cos();
            im += tap * angle.sin();
        }
        20.0 * re.hypot(im).log10()
    };
    assert!(
        2.0 * response_44_20k.abs() < 0.05,
        "44.1 kHz @ 20 kHz roundtrip: {} dB",
        2.0 * response_44_20k
    );
    // 28 kHz and above folds to 20 kHz and below.
    let mut hz = 28_000.0;
    while hz <= 48_000.0 {
        assert!(response_db(hz) < -70.0, "{hz} Hz: {}", response_db(hz));
        hz += 250.0;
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
