//! Probe the live inserts, including automation between host blocks.
use super::common::*;
use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};

fn difference(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0., f32::max)
}

#[test]
fn mix_automation_is_sample_partition_independent() {
    let signal = sine(731., 0.25, 16384);
    for (id, params) in [
        (
            "oxitone.eq",
            &[
                ("band2.freqHz", 800.),
                ("band2.gainDb", 15.),
                ("band3.q", 3.),
            ][..],
        ),
        ("oxitone.filter", &[("cutoffHz", 110.), ("resonance", 1.7)]),
        (
            "oxitone.reverb",
            &[
                ("predelayMs", 63.25),
                ("lowpassHz", 4500.),
                ("damping", 0.7),
                ("decaySeconds", 5.0),
            ],
        ),
        (
            "oxitone.delay",
            &[
                ("timeSeconds", 0.075),
                ("ducking", 0.8),
                ("feedbackFilterHz", 1200.),
            ],
        ),
    ] {
        let run = |block| {
            let mut fx = configured(id, &[]);
            render(fx.as_mut(), &signal[..721], &signal[..721], block);
            set(fx.as_mut(), params);
            render(fx.as_mut(), &signal[721..], &signal[721..], block)
        };
        let delta = difference(&run(17)[0], &run(256)[0]);
        eprintln!("{id} 17 vs 256 frames, max error {delta}");
        assert_eq!(delta, 0.);
    }
}

#[test]
fn cutoff_sweep_preserves_dc_without_gain_spikes() {
    let mut fx = configured("oxitone.filter", &[("cutoffHz", 18000.), ("slope", 1.)]);
    let dc = vec![0.5; 16384];
    render(fx.as_mut(), &dc, &dc, 127);
    set(fx.as_mut(), &[("cutoffHz", 40.), ("resonance", 1.3)]);
    let out = render(fx.as_mut(), &dc, &dc, 127);
    let delta = difference(&out[0], &dc);
    eprintln!("LP sweep on 0.5 DC, max error {delta}");
    assert!(delta < 1e-6);
}

#[test]
fn transient_on_one_side_ducks_a_sustained_echo_without_a_step() {
    let mut fx = configured(
        "oxitone.delay",
        &[("timeSeconds", 0.1), ("feedback", 0.), ("ducking", 0.45)],
    );
    let mut l = vec![0.; 7000];
    let mut r = l.clone();
    l[..2200].fill(0.2);
    r[6100] = 1.;
    let [wet, _] = render(fx.as_mut(), &l, &r, 128);
    let step = wet[6080..6400]
        .windows(2)
        .map(|w| (w[0] - w[1]).abs())
        .fold(0., f32::max);
    eprintln!("echo maximum step {step}");
    assert!(step < 0.002);
    assert!(wet[6500] < wet[6099] * 0.5);
}

#[test]
fn stationary_responses_match_reference_biquads() {
    use BiquadKind::*;
    let mut impulse = vec![0.; 4096];
    impulse[0] = 0.75;
    for hz in [35., 1200., 18800.] {
        for (mode, kind) in [
            Lowpass, Highpass, Bandpass, Notch, Allpass, LowShelf, Peak, HighShelf,
        ]
        .into_iter()
        .enumerate()
        {
            let (q, gain) = match kind {
                LowShelf => (1., -13.),
                HighShelf => (1., 12.),
                Peak => (2.3, 9.),
                _ => (1.7, 0.),
            };
            let mut reference = BiquadF64::new(design(kind, RATE, hz, q, gain));
            let expected: Vec<_> = impulse.iter().map(|&x| reference.next(x)).collect();
            let mut fx = match kind {
                LowShelf => configured(
                    "oxitone.eq",
                    &[("band1.freqHz", hz), ("band1.gainDb", gain)],
                ),
                HighShelf => configured(
                    "oxitone.eq",
                    &[("band4.freqHz", hz), ("band4.gainDb", gain)],
                ),
                Peak => configured(
                    "oxitone.eq",
                    &[("band2.freqHz", hz), ("band2.gainDb", gain), ("band2.q", q)],
                ),
                _ => configured(
                    "oxitone.filter",
                    &[("cutoffHz", hz), ("resonance", q), ("mode", mode as f64)],
                ),
            };
            let wet = render(fx.as_mut(), &impulse, &impulse, 128);
            let err = difference(&wet[0], &expected);
            assert!(err < 2e-6, "{kind:?} {hz} Hz, max error {err}");
        }
    }
}

#[test]
fn predelay_moves_between_fixed_taps_then_settles() {
    // Halfway through the 12 ms fade the zero-delay tap has half gain.
    // Probe both directions before the 100 ms tap can contribute.
    let run = |initial: f64, next: f64, at: usize| {
        let mut fx = configured("oxitone.reverb", &[("predelayMs", initial)]);
        let silence = vec![0.; 1000];
        render(fx.as_mut(), &silence, &silence, 128);
        set(fx.as_mut(), &[("predelayMs", next)]);
        let mut click = vec![0.; 3900];
        click[at] = 0.7;
        render(fx.as_mut(), &click, &click, 127)
    };
    let dry = run(0., 0., 287);
    let early = run(0., 100., 287);
    let late = run(100., 0., 287);
    for ch in 0..2 {
        let half: Vec<_> = dry[ch].iter().map(|s| s * 0.5).collect();
        assert!(rms(&half) > 1e-4);
        assert!(difference(&early[ch], &half) < 1e-6);
        assert!(difference(&late[ch], &half) < 1e-6);
    }
    assert_eq!(run(100., 0., 900), run(0., 0., 900));
}

#[test]
fn wet_filters_have_calibrated_corners_and_bypass() {
    let click = {
        let mut x = vec![0.; 4096];
        x[0] = 1.;
        x
    };
    let wet = |hp, lp| {
        let mut fx = configured(
            "oxitone.delay",
            &[
                ("timeSeconds", 0.025),
                ("feedback", 0.5),
                ("feedbackFilterHz", lp),
                ("highpassHz", hp),
            ],
        );
        render(fx.as_mut(), &click, &click, 128)
    };
    let response = |y: &[Vec<f32>; 2], hz: f64| amplitude(&y[0][2400..3600], hz) * 1200.;
    for hz in [1000., 4600., 12000., 18000.] {
        let level = response(&wet(20., hz), hz);
        assert!(
            (level - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-5,
            "{hz}: {level}"
        );
    }
    let ratio = response(&wet(480., 4600.), 480.) / response(&wet(20., 4600.), 480.);
    assert!((ratio - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-5);
}

#[test]
fn automated_long_echo_reaches_the_requested_sample() {
    let mut fx = configured("oxitone.delay", &[("timeSeconds", 0.1), ("feedback", 0.)]);
    let silence = vec![0.; 256];
    render(fx.as_mut(), &silence, &silence, 128);
    set(fx.as_mut(), &[("timeSeconds", 2.)]);
    let quiet = vec![0.; RATE as usize * 6];
    render(fx.as_mut(), &quiet, &quiet, 256);
    let mut input = vec![0.; 96003];
    input[0] = 1.;
    let [out, _] = render(fx.as_mut(), &input, &input, 127);
    assert_eq!(out[96000], 1.);
    assert_eq!(
        out[..96000]
            .iter()
            .copied()
            .map(f32::abs)
            .fold(0., f32::max),
        0.
    );
}
