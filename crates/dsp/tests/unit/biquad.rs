use super::*;
use core::f64::consts::TAU;

/// DFT magnitude of the impulse response at `freq_hz` (coarse probe).
fn response_at(kind: BiquadKind, cutoff: f64, q: f64, gain_db: f64, freq: f64) -> f64 {
    let sr = 48_000.0;
    let mut b = Biquad::new(design(kind, sr, cutoff, q, gain_db));
    let n = 8192;
    let (mut re, mut im) = (0.0, 0.0);
    for i in 0..n {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let y = b.next(x) as f64;
        let ang = -TAU * freq * i as f64 / sr;
        re += y * ang.cos();
        im += y * ang.sin();
    }
    (re * re + im * im).sqrt()
}

#[test]
fn lowpass_passes_low_rejects_high() {
    let low = response_at(BiquadKind::Lowpass, 1000.0, 0.707, 0.0, 100.0);
    let high = response_at(BiquadKind::Lowpass, 1000.0, 0.707, 0.0, 10_000.0);
    assert!((low - 1.0).abs() < 0.05, "passband {low}");
    assert!(high < 0.02, "stopband {high}");
}

#[test]
fn highpass_is_the_mirror() {
    let low = response_at(BiquadKind::Highpass, 1000.0, 0.707, 0.0, 100.0);
    let high = response_at(BiquadKind::Highpass, 1000.0, 0.707, 0.0, 10_000.0);
    assert!(low < 0.02, "stopband {low}");
    assert!((high - 1.0).abs() < 0.05, "passband {high}");
}

#[test]
fn bandpass_peaks_at_center() {
    let center = response_at(BiquadKind::Bandpass, 2000.0, 2.0, 0.0, 2000.0);
    let far = response_at(BiquadKind::Bandpass, 2000.0, 2.0, 0.0, 200.0);
    assert!((center - 1.0).abs() < 0.1, "center {center}");
    assert!(far < 0.2, "far {far}");
}

#[test]
fn notch_rejects_center_and_passes_wings() {
    let center = response_at(BiquadKind::Notch, 1500.0, 2.0, 0.0, 1500.0);
    let low = response_at(BiquadKind::Notch, 1500.0, 2.0, 0.0, 100.0);
    let high = response_at(BiquadKind::Notch, 1500.0, 2.0, 0.0, 10_000.0);
    assert!(center < 0.05, "notch center {center}");
    assert!((low - 1.0).abs() < 0.05, "notch low {low}");
    assert!((high - 1.0).abs() < 0.05, "notch high {high}");
}

#[test]
fn allpass_preserves_unity_magnitude_and_shifts_phase() {
    for freq in [100.0, 1500.0, 10_000.0] {
        let mag = response_at(BiquadKind::Allpass, 1500.0, 0.707, 0.0, freq);
        assert!((mag - 1.0).abs() < 0.05, "allpass {freq} mag {mag}");
    }
    let sr = 48_000.0;
    let mut ap = BiquadF64::new(design(BiquadKind::Allpass, sr, 1000.0, 0.707, 0.0));
    let input: Vec<f32> = (0..4096)
        .map(|i| (TAU * 1000.0 * i as f64 / sr).sin() as f32)
        .collect();
    let mut output = input.clone();
    ap.process(&mut output);
    let diff: f32 = input[2048..]
        .iter()
        .zip(&output[2048..])
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(diff > 1.5, "phase inversion near cutoff expected: {diff}");
}

#[test]
fn peak_boosts_by_gain_db() {
    let center = response_at(BiquadKind::Peak, 1000.0, 1.0, 6.0, 1000.0);
    let unity = response_at(BiquadKind::Peak, 1000.0, 1.0, 6.0, 100.0);
    assert!((center - 2.0).abs() < 0.2, "boost {center}");
    assert!((unity - 1.0).abs() < 0.1, "unity {unity}");
}

#[test]
fn shelves_split_low_and_high() {
    let low = response_at(BiquadKind::LowShelf, 500.0, 0.707, 12.0, 50.0);
    let high = response_at(BiquadKind::LowShelf, 500.0, 0.707, 12.0, 10_000.0);
    assert!((low - 4.0).abs() < 0.8, "shelf {low}");
    assert!((high - 1.0).abs() < 0.1, "unity {high}");
    let low = response_at(BiquadKind::HighShelf, 2000.0, 0.707, 12.0, 50.0);
    let high = response_at(BiquadKind::HighShelf, 2000.0, 0.707, 12.0, 10_000.0);
    assert!((low - 1.0).abs() < 0.1, "unity {low}");
    assert!((high - 4.0).abs() < 0.8, "shelf {high}");
}

#[test]
fn f64_state_handles_low_cutoff() {
    let mut b = BiquadF64::new(design(BiquadKind::Lowpass, 48_000.0, 10.0, 0.707, 0.0));
    let mut impulse = [0.0f32; 65_536];
    impulse[0] = 1.0;
    b.process(&mut impulse);
    assert!(impulse.iter().all(|x| x.is_finite()));
    let tail_energy: f64 = impulse[32_768..].iter().map(|&x| (x as f64).powi(2)).sum();
    let head_energy: f64 = impulse[..1024].iter().map(|&x| (x as f64).powi(2)).sum();
    assert!(tail_energy < head_energy * 1e-3, "tail {tail_energy}");
}

#[test]
fn impulse_tail_flushes_to_exact_zero() {
    let mut b = Biquad::new(design(BiquadKind::Lowpass, 48_000.0, 100.0, 0.707, 0.0));
    let mut buf = [0.0f32; 300_000];
    buf[0] = 1.0;
    b.process(&mut buf);
    assert!(buf[200_000..].iter().all(|&x| x == 0.0));
}

#[test]
fn f32_remains_finite_near_nyquist_at_low_sample_rate() {
    for kind in [
        BiquadKind::Lowpass,
        BiquadKind::Highpass,
        BiquadKind::Bandpass,
        BiquadKind::Notch,
        BiquadKind::Allpass,
    ] {
        let mut b = Biquad::new(design(kind, 22_050.0, 20_000.0, 24.0, 0.0));
        let mut buf = [0.0f32; 4096];
        buf[0] = 1.0;
        b.process(&mut buf);
        assert!(
            buf.iter().all(|&x| x.is_finite() && x.abs() < 100.0),
            "{kind:?} diverged near Nyquist at 22.05 kHz"
        );
    }
}

#[test]
fn zero_resonance_is_flat_below_the_cutoff_and_full_resonance_peaks_by_20_db() {
    let db =
        |q: f64, freq: f64| 20.0 * response_at(BiquadKind::Lowpass, 4000.0, q, 0.0, freq).log10();
    let flat = resonance_q(0.0);
    assert!(
        db(flat, 2000.0).abs() < 0.3,
        "half the cutoff: {} dB",
        db(flat, 2000.0)
    );
    assert!(
        (db(flat, 4000.0) + 3.0).abs() < 0.2,
        "cutoff: {} dB",
        db(flat, 4000.0)
    );
    // No frequency is louder than the input.
    assert!((100..4000)
        .step_by(100)
        .all(|hz| db(flat, hz as f64) < 0.05));
    assert!((db(resonance_q(1.0), 4000.0) - 20.0).abs() < 0.3);
    assert_eq!(resonance_q(-1.0), resonance_q(0.0));
    assert_eq!(resonance_q(2.0), resonance_q(1.0));
}

#[test]
fn quiet_impulse_retains_the_low_cutoff_response_at_high_rates() {
    let gain = 2.0_f32.powi(-45);
    for rate in [44_100., 48_000., 96_000., 192_000., 384_000.] {
        let coeffs = design(BiquadKind::Lowpass, rate, 10., 0.707, 0.);
        let mut reference = BiquadF64::new(coeffs);
        let mut quiet = BiquadF64::new(coeffs);
        for i in 0..8192 {
            let sample = if i == 0 { 1. } else { 0. };
            assert_eq!(
                quiet.next(sample * gain),
                reference.next(sample) * gain,
                "rate={rate} frame={i}"
            );
        }
    }
}

#[test]
fn f64_rejects_nonfinite_state_and_eventually_sleeps() {
    let mut filter = BiquadF64::new(design(BiquadKind::Lowpass, 48_000., 1000., 0.707, 0.));
    filter.next(f32::NAN);
    assert!(filter.is_silent());
    filter.next(1.);
    assert!(!filter.is_silent());
    for _ in 0..16_384 {
        filter.next(0.);
    }
    assert!(filter.is_silent());
}
