use super::{TimbreParams, TimbreStage};

fn sine_rms(stage: &mut TimbreStage, p: &TimbreParams, freq_hz: f64) -> f64 {
    stage.reset();
    let rate = 48_000.0;
    let mut sum_sq = 0.0;
    let count = 2400;
    for n in 0..(count + 1200) {
        let s = (std::f64::consts::TAU * freq_hz * n as f64 / rate).sin();
        let y = stage.process([s, s], p, false)[0];
        if n >= 1200 {
            sum_sq += y * y;
        }
    }
    (sum_sq / count as f64).sqrt()
}

#[test]
fn flat_profile_at_extreme_cuts_passes_unity_and_telephone_bandlimits() {
    let mut stage = TimbreStage::default();
    stage.prepare(48_000.0);
    let flat = TimbreParams {
        profile: 0,
        amount: 1.0,
        low_cut_hz: 20.0,
        high_cut_hz: 20_000.0,
        resonance: 0.0,
    };
    let ref_rms = std::f64::consts::FRAC_1_SQRT_2;
    for f in [80.0, 1000.0, 12_000.0] {
        let rms = sine_rms(&mut stage, &flat, f);
        assert!(
            (rms - ref_rms).abs() < 1e-4,
            "flat profile altered {f} Hz: {rms}"
        );
    }

    let phone = TimbreParams {
        profile: 4,
        amount: 1.0,
        low_cut_hz: 320.0,
        high_cut_hz: 3100.0,
        resonance: 0.25,
    };
    let low = sine_rms(&mut stage, &phone, 90.0);
    let mid = sine_rms(&mut stage, &phone, 1380.0);
    let high = sine_rms(&mut stage, &phone, 10_000.0);
    assert!(mid > ref_rms * 1.4, "telephone mid presence missing: {mid}");
    assert!(
        low < mid * 0.08,
        "telephone low cut insufficient: {low} vs {mid}"
    );
    assert!(
        high < mid * 0.08,
        "telephone high cut insufficient: {high} vs {mid}"
    );
}

#[test]
fn all_seven_medium_profiles_have_distinct_responses() {
    let mut stage = TimbreStage::default();
    stage.prepare(48_000.0);
    let mut vectors = Vec::new();
    for profile in 0..=6 {
        let p = TimbreParams {
            profile,
            amount: 0.9,
            low_cut_hz: 25.0,
            high_cut_hz: 19_500.0,
            resonance: 0.1,
        };
        let v = [
            sine_rms(&mut stage, &p, 100.0),
            sine_rms(&mut stage, &p, 1250.0),
            sine_rms(&mut stage, &p, 7500.0),
        ];
        vectors.push(v);
    }
    for i in 0..vectors.len() {
        for j in (i + 1)..vectors.len() {
            let diff = (vectors[i][0] - vectors[j][0]).abs()
                + (vectors[i][1] - vectors[j][1]).abs()
                + (vectors[i][2] - vectors[j][2]).abs();
            assert!(
                diff > 0.02,
                "profiles {i} and {j} response too close: {diff}"
            );
        }
    }
}

#[test]
fn extreme_resonant_cutoffs_avoid_phase_cancellation_notches_and_profile_switches_smoothly() {
    let mut stage = TimbreStage::default();
    stage.prepare(48_000.0);
    let ref_rms = std::f64::consts::FRAC_1_SQRT_2;

    // Previously `low_cut_hz = 22 Hz` and `high_cut_hz = 19800 Hz` at high resonance blended
    // 50% dry with a 180-deg phase-shifted resonant biquad, digging deep cancellation notches.
    for low_cut_hz in [20.0, 20.1, 21.0, 22.0, 24.0] {
        let p = TimbreParams {
            profile: 0,
            amount: 0.0,
            low_cut_hz,
            high_cut_hz: 20_000.0,
            resonance: 1.0,
        };
        let bass = sine_rms(&mut stage, &p, 32.0);
        assert!(
            bass > ref_rms * 0.82,
            "resonant low_cut_hz={low_cut_hz} notched 32 Hz bass: rms={bass}"
        );
    }

    for high_cut_hz in [19_600.0, 19_800.0, 19_980.0, 20_000.0] {
        let p = TimbreParams {
            profile: 0,
            amount: 0.0,
            low_cut_hz: 20.0,
            high_cut_hz,
            resonance: 1.0,
        };
        let air = sine_rms(&mut stage, &p, 16_000.0);
        assert!(
            air > ref_rms * 0.78,
            "resonant high_cut_hz={high_cut_hz} notched 16 kHz air: rms={air}"
        );
    }

    // Live switching across steep profiles (+/-24 dB shelves) must crossfade without DF2T pops.
    stage.reset();
    let profiles = [1u8, 4, 3, 6, 0, 5];
    let mut prev = 0.0;
    let mut max_step = 0.0_f64;
    for n in 0..6000 {
        let p = TimbreParams {
            profile: profiles[(n / 1000) % profiles.len()],
            amount: 1.0,
            low_cut_hz: 30.0,
            high_cut_hz: 18_000.0,
            resonance: 0.5,
        };
        let s = 0.6 * (std::f64::consts::TAU * 220.0 * n as f64 / 48_000.0).sin();
        let y = stage.process([s, s], &p, false)[0];
        if n > 32 {
            max_step = max_step.max((y - prev).abs());
        }
        prev = y;
    }
    assert!(
        max_step < 0.08,
        "live timbreProfile switch popped: max_step={max_step}"
    );
}
