use super::*;

fn env() -> Adsr {
    // 1 kHz sample rate: 1 ms == 1 sample for readable assertions.
    let mut e = Adsr::new(1000.0);
    e.set_params(0.010, 0.010, 0.5, 0.010);
    e
}

#[test]
fn attack_reaches_peak_sample_accurately() {
    let mut e = env();
    e.note_on();
    let out: Vec<f32> = (0..10).map(|_| e.next_sample()).collect();
    assert!((out[0] - 0.1).abs() < 1e-6);
    for (i, &v) in out.iter().enumerate().skip(1) {
        assert!((v - out[i - 1] - 0.1).abs() < 1e-5);
    }
    assert_eq!(e.level(), 1.0);
    assert_eq!(e.stage(), AdsrStage::Decay);
}

#[test]
fn decay_lands_on_sustain_and_holds() {
    let mut e = env();
    e.note_on();
    for _ in 0..20 {
        e.next_sample();
    }
    assert_eq!(e.stage(), AdsrStage::Sustain);
    assert_eq!(e.level(), 0.5);
    assert_eq!(e.next_sample(), 0.5);
}

#[test]
fn release_from_sustain_reaches_idle() {
    let mut e = env();
    e.note_on();
    for _ in 0..20 {
        e.next_sample();
    }
    e.note_off();
    assert_eq!(e.stage(), AdsrStage::Release);
    for _ in 0..10 {
        e.next_sample();
    }
    assert_eq!(e.stage(), AdsrStage::Idle);
    assert_eq!(e.next_sample(), 0.0);
}

#[test]
fn release_during_attack_starts_from_current_level() {
    let mut e = env();
    e.note_on();
    for _ in 0..5 {
        e.next_sample();
    }
    let level = e.level();
    assert!((level - 0.5).abs() < 1e-6);
    e.note_off();
    assert!((e.next_sample() - (level - 0.05)).abs() < 1e-5);
}

#[test]
fn zero_times_jump_segments() {
    let mut e = Adsr::new(1000.0);
    e.set_params(0.0, 0.0, 0.25, 0.0);
    e.note_on();
    assert_eq!(e.stage(), AdsrStage::Sustain);
    assert_eq!(e.level(), 0.25);
    e.note_off();
    assert_eq!(e.stage(), AdsrStage::Idle);
}

#[test]
fn curved_segments_keep_duration_endpoints_and_retrigger_continuity() {
    for curve in [-1., -0.5, 0.5, 1.] {
        let mut e = env();
        e.set_curves(curve, curve, curve);
        e.note_on();
        let first: Vec<_> = (0..10).map(|_| e.next_sample()).collect();
        assert!(first.windows(2).all(|v| v[1] >= v[0]));
        assert_eq!(e.stage(), AdsrStage::Decay);
        assert_eq!(e.level(), 1.);
        for _ in 0..10 {
            e.next_sample();
        }
        assert_eq!(e.level(), 0.5);
        assert_eq!(e.stage(), AdsrStage::Sustain);
        e.note_off();
        let start = e.level();
        e.next_sample();
        assert!(e.level() < start);
        let at = e.level();
        e.note_on();
        assert_eq!(at, e.level());
        e.next_sample();
        assert!(e.level() > at);
        e.note_off();
        for _ in 0..10 {
            e.next_sample();
        }
        assert_eq!(e.stage(), AdsrStage::Idle);
        assert_eq!(e.level(), 0.);
    }
}

#[test]
fn sustain_param_update_during_sustain_updates_level_and_releases_smoothly() {
    let mut e = env();
    e.note_on();
    for _ in 0..20 {
        e.next_sample();
    }
    assert_eq!(e.stage(), AdsrStage::Sustain);
    assert_eq!(e.level(), 0.5);

    e.set_params(0.010, 0.010, 0.2, 0.010);
    assert!((e.level() - 0.2).abs() < 1e-6);
    assert!((e.next_sample() - 0.2).abs() < 1e-6);

    e.note_off();
    let first_release = e.next_sample();
    assert!(
        (first_release - 0.18).abs() < 1e-5,
        "expected smooth release from updated sustain 0.2, got {first_release}"
    );
}

#[test]
fn level_after_predicts_every_stage() {
    for curve in [0., 0.7] {
        let mut env = Adsr::new(1000.);
        env.set_params(0.02, 0.03, 0.4, 0.05);
        env.set_curves(curve, -curve, curve);
        env.note_on();
        let mut levels = vec![env.level()];
        let mut ahead = vec![];
        for i in 0..160 {
            if i == 70 {
                env.note_off();
            }
            ahead.push([1, 7, 32].map(|n| (i + n as usize, env.level_after(n))));
            env.next_sample();
            levels.push(env.level());
        }
        for (i, predicted) in ahead.iter().enumerate() {
            for &(at, level) in predicted {
                // A release that starts in between cannot be foreseen.
                if at < levels.len() && (i >= 70 || at <= 70) {
                    assert!((levels[at] - level).abs() < 1e-6, "{i} -> {at}");
                }
            }
        }
    }
}
