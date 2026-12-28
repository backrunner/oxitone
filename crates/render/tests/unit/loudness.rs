use super::*;

/// Render `frames` of a stereo sine through the meter.
fn meter_sine(sample_rate: u32, seconds: f64, amplitude: f32, hz: f64) -> FileMeter {
    let mut meter = FileMeter::new(sample_rate, 128);
    let total = (seconds * f64::from(sample_rate)) as usize;
    let mut done = 0;
    while done < total {
        let n = (total - done).min(128);
        let l: Vec<f32> = (0..n)
            .map(|i| {
                amplitude
                    * (2.0 * std::f32::consts::PI * hz as f32 * (done + i) as f32
                        / sample_rate as f32)
                        .sin()
            })
            .collect();
        let r = l.clone();
        meter.add_block(&l, &r);
        done += n;
    }
    meter
}

#[test]
fn integrated_loudness_of_1khz_sine_matches_r128_reference() {
    // BS.1770 reference: a 1 kHz sine at 0.5 FS per channel measures
    // about -6.0 LUFS integrated (stereo, equal weights).
    let meter = meter_sine(48_000, 4.0, 0.5, 1000.0);
    let (peak, _tp, lufs) = meter.finish();
    assert!((peak - (-6.02)).abs() < 0.1, "peak {peak}");
    assert!((lufs - (-6.02)).abs() < 0.02, "lufs {lufs}");
}

#[test]
fn silence_reports_minus_infinity() {
    let meter = FileMeter::new(48_000, 128);
    let (peak, tp, lufs) = meter.finish();
    assert!(peak.is_infinite() && peak < 0.0);
    assert!(tp.is_infinite() && tp < 0.0);
    assert!(lufs.is_infinite() && lufs < 0.0);
}

#[test]
fn louder_signal_measures_louder() {
    let quiet = meter_sine(48_000, 4.0, 0.1, 440.0);
    let loud = meter_sine(48_000, 4.0, 0.8, 440.0);
    let (_, _, quiet_lufs) = quiet.finish();
    let (_, _, loud_lufs) = loud.finish();
    let delta = loud_lufs - quiet_lufs;
    assert!((delta - 18.06).abs() < 0.5, "delta {delta}");
}

#[test]
fn high_sample_rate_96khz_low_freq_loudness_matches_48khz() {
    // Verifies BiquadF64 stability of the 38 Hz K-weighting HPF at 96 kHz.
    let m48 = meter_sine(48_000, 4.0, 0.5, 50.0);
    let m96 = meter_sine(96_000, 4.0, 0.5, 50.0);
    let (_, _, lufs48) = m48.finish();
    let (_, _, lufs96) = m96.finish();
    assert!(
        (lufs96 - lufs48).abs() < 0.15,
        "96 kHz ({lufs96:.2}) vs 48 kHz ({lufs48:.2}) 50 Hz LUFS diverged"
    );
}

#[test]
fn loudness_waits_for_the_whole_window_and_includes_the_last_frame() {
    for rate in [11_025, 47_999, 48_000, 96_001, 123_457] {
        let frames = (4 * rate as usize + 5) / 10;
        let mut meter = FileMeter::new(rate, 127);
        let mut final_hit = FileMeter::new(rate, 127);
        for n in (0..frames - 1).step_by(127) {
            let count = (frames - 1 - n).min(127);
            let tone = &[0.25; 127][..count];
            let zeros = &[0.; 127][..count];
            meter.add_block(tone, zeros);
            final_hit.add_block(zeros, zeros);
        }
        assert_eq!(meter.finish().2, f64::NEG_INFINITY, "{rate} Hz");
        meter.add_block(&[0.25], &[0.]);
        final_hit.add_block(&[0.], &[0.5]);
        assert!(meter.finish().2.is_finite(), "{rate} Hz");
        assert!(final_hit.finish().2.is_finite(), "{rate} Hz");
    }
}

#[test]
fn k_weighting_keeps_finite_energy_above_the_float32_intermediate_range() {
    let baseline = meter_sine(48_000, 0.5, 0.75, 12_000.).finish().2;
    let loud = meter_sine(48_000, 0.5, 0.75 * f32::MAX, 12_000.).finish().2;
    let gain = 20. * f64::from(f32::MAX).log10();
    assert!(
        (loud - baseline - gain).abs() < 1e-5,
        "{loud} vs {baseline} + {gain}"
    );
}

#[test]
fn finite_overload_is_reported_even_if_the_reconstructed_peak_exceeds_float32() {
    let mut file = FileMeter::new(48_000, 2);
    let loud = 0.9 * f32::MAX;
    file.add_block(&[0.; 2], &[loud; 2]);
    let (sample, reconstructed, _) = file.finish();
    assert!(reconstructed.is_finite(), "{reconstructed}");
    assert!((reconstructed - sample - 20. * 1.2715325_f64.log10()).abs() < 1e-6);
}
