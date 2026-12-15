use super::*;
use crate::controls::Controls;

const RATE: f64 = 192_000.0;

#[test]
fn bit_depth_selects_exact_code_count_and_has_a_silent_center() {
    for bits in 3..=12 {
        assert_eq!(quantize(0.0, bits), 0.0);
        let mut previous = quantize(-1.0, bits);
        let mut codes = 1;
        for i in -8192..=8192 {
            let value = quantize(f64::from(i) / 8192.0, bits);
            if value != previous {
                assert_eq!(value - previous, 1.0 / f64::from(1 << bits));
                codes += 1;
                previous = value;
            }
        }
        assert_eq!(codes, 1 << bits);
    }
}

#[test]
fn stereo_hold_tracks_non_integer_periods_and_reset_is_silent() {
    let mut color = Color::default();
    let params = Controls {
        crush: 1.0,
        crush_hz: 8100.0,
        ..Controls::default()
    };
    let mix = params.levels(RATE);
    let mut changes = 0;
    for i in 0..19200 {
        let old = color.clock;
        let x = if (i / 20) % 3 == 0 { 0.25 } else { -0.125 };
        let output = color.tick([x, -x], &mix, 6, RATE, true);
        assert_eq!(output[0], -output[1]);
        if color.clock > old {
            changes += 1;
        }
    }
    assert_eq!(changes, 810);
    let tail = color.tail(RATE, false, &mix);
    for _ in 0..tail {
        color.tick([0.0; 2], &mix, 6, RATE, false);
    }
    assert_eq!(color.tail(RATE, false, &mix), 0);
    assert_eq!(color.tick([0.0; 2], &mix, 6, RATE, false), [0.0; 2]);
}

#[test]
fn dc_is_rejected_even_for_a_constant_asymmetric_input_and_bypass_is_exact() {
    for (warmth, crush) in [(1.0, 0.0), (0.0, 1.0), (0.8, 1.0)] {
        let mut color = Color::default();
        let mix = Controls {
            warmth,
            crush,
            ..Controls::default()
        }
        .levels(RATE);
        let dry = [0.25, -0.1];
        for _ in 0..48000 {
            color.tick(dry, &mix, 4, RATE, true);
        }
        let out = color.tick(dry, &mix, 4, RATE, true);
        assert!(out.iter().all(|x| x.abs() < 1e-9));
        assert_eq!(
            color.tick(dry, &Controls::default().levels(RATE), 4, RATE, true),
            dry
        );
    }
}

#[test]
fn warmth_prefilter_rolloff_is_sample_rate_invariant_across_44k1_to_192k() {
    let measure_rms = |host_rate: f64| -> f64 {
        let rate_4x = host_rate * crate::FACTOR as f64;
        let mut color = Color::default();
        let mix = Controls {
            warmth: 1.0,
            drive_db: 12.0,
            tone_hz: 12_000.0,
            ..Controls::default()
        }
        .levels(rate_4x);
        let frames = (rate_4x * 0.08) as usize;
        let skip = (rate_4x * 0.03) as usize;
        let mut sum_sq = 0.0;
        for n in 0..frames {
            // 14.08 kHz (2nd harmonic of A8 7040 Hz) sits right above the 13.44 kHz prefilter corner.
            let s = 0.24 * (std::f64::consts::TAU * 14_080.0 * n as f64 / rate_4x).sin();
            let y = color.tick([s, s], &mix, 8, rate_4x, true)[0];
            if n >= skip {
                sum_sq += y * y;
            }
        }
        (sum_sq / (frames - skip) as f64).sqrt()
    };

    let ref_rms = measure_rms(48_000.0);
    for host_rate in [44_100.0, 96_000.0, 192_000.0] {
        let rms = measure_rms(host_rate);
        let err_db = 20.0 * (rms / ref_rms).log10();
        assert!(
            err_db.abs() < 0.35,
            "warmth HF attenuation drifted at {host_rate} Hz: {err_db:.3} dB"
        );
    }
}
