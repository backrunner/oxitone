//! Behavioral tests for `oxitone.isolator` and upgraded `chorus`, `bitcrush`, `delay`, `gate`.

use crate::common::{amplitude, configured, render, rms, sine};

#[test]
fn isolator_splits_kills_and_cuts_bands() {
    let sub = sine(60., 0.4, 8192);
    let mid = sine(900., 0.4, 8192);
    let hi = sine(9000., 0.4, 8192);

    // Unity defaults pass all three bands flat.
    let mut flat = configured("oxitone.isolator", &[]);
    let out_lo = render(flat.as_mut(), &sub, &sub, 128);
    flat.reset();
    let out_mid = render(flat.as_mut(), &mid, &mid, 128);
    flat.reset();
    let out_hi = render(flat.as_mut(), &hi, &hi, 128);
    assert!((rms(&out_lo[0][2048..]) - rms(&sub[2048..])).abs() < 0.01);
    assert!((rms(&out_mid[0][2048..]) - rms(&mid[2048..])).abs() < 0.01);
    assert!((rms(&out_hi[0][2048..]) - rms(&hi[2048..])).abs() < 0.01);

    // Per-band kills suppress their target band without touching others.
    for (param, killed, kept) in [
        ("lowKill", &sub, &mid),
        ("midKill", &mid, &hi),
        ("highKill", &hi, &sub),
    ] {
        let mut inst = configured("oxitone.isolator", &[(param, 1.)]);
        let dead = render(inst.as_mut(), killed, killed, 128);
        inst.reset();
        let alive = render(inst.as_mut(), kept, kept, 128);
        assert!(
            rms(&dead[0][2048..]) < rms(&killed[2048..]) * 0.04,
            "{param} failed to kill band: rms={}",
            rms(&dead[0][2048..])
        );
        assert!(
            rms(&alive[0][2048..]) > rms(&kept[2048..]) * 0.85,
            "{param} unexpectedly attenuated neighboring band"
        );
    }

    // Simultaneous 24 dB/oct low-cut and high-cut.
    let mut cuts = configured(
        "oxitone.isolator",
        &[("highpassHz", 400.), ("lowpassHz", 2500.)],
    );
    let cut_lo = render(cuts.as_mut(), &sub, &sub, 128);
    cuts.reset();
    let cut_mid = render(cuts.as_mut(), &mid, &mid, 128);
    cuts.reset();
    let cut_hi = render(cuts.as_mut(), &hi, &hi, 128);
    assert!(rms(&cut_lo[0][2048..]) < rms(&sub[2048..]) * 0.05);
    assert!(rms(&cut_hi[0][2048..]) < rms(&hi[2048..]) * 0.12);
    assert!(rms(&cut_mid[0][2048..]) > rms(&mid[2048..]) * 0.85);
}

#[test]
fn chorus_ensemble_and_wet_filters_shape_output() {
    let tone = sine(440., 0.4, 8192);
    let mut dual = configured("oxitone.chorus", &[("voices", 0.), ("depth", 0.7)]);
    let mut ensemble = configured("oxitone.chorus", &[("voices", 1.), ("depth", 0.7)]);
    let out_dual = render(dual.as_mut(), &tone, &tone, 128);
    let out_ens = render(ensemble.as_mut(), &tone, &tone, 128);
    let diff = out_dual[0]
        .iter()
        .zip(&out_ens[0])
        .map(|(a, b)| (a - b).abs())
        .fold(0f32, f32::max);
    assert!(diff > 0.02, "ensemble should differ from dual: diff={diff}");

    let sub = sine(80., 0.5, 8192);
    let mut hp_off = configured("oxitone.chorus", &[("depth", 0.), ("delayMs", 5.)]);
    let mut hp_on = configured(
        "oxitone.chorus",
        &[("depth", 0.), ("delayMs", 5.), ("highpassHz", 800.)],
    );
    let y_off = render(hp_off.as_mut(), &sub, &sub, 128);
    let y_on = render(hp_on.as_mut(), &sub, &sub, 128);
    let wet_off: Vec<f32> = y_off[0]
        .iter()
        .zip(&sub)
        .map(|(y, x)| y - 0.5 * x)
        .collect();
    let wet_on: Vec<f32> = y_on[0].iter().zip(&sub).map(|(y, x)| y - 0.5 * x).collect();
    assert!(rms(&wet_on[2048..]) < rms(&wet_off[2048..]) * 0.25);

    let bright = sine(8000., 0.5, 8192);
    let mut lp_on = configured(
        "oxitone.chorus",
        &[("depth", 0.), ("delayMs", 5.), ("lowpassHz", 1200.)],
    );
    let y_lp = render(lp_on.as_mut(), &bright, &bright, 128);
    let wet_lp: Vec<f32> = y_lp[0]
        .iter()
        .zip(&bright)
        .map(|(y, x)| y - 0.5 * x)
        .collect();
    assert!(rms(&wet_lp[2048..]) < rms(&bright[2048..]) * 0.15);
}

#[test]
fn bitcrush_drive_wavefold_and_post_lowpass() {
    let tone = sine(400., 0.4, 8192);
    let mut round = configured(
        "oxitone.bitcrush",
        &[
            ("bits", 12.),
            ("rateHz", 48000.),
            ("driveDb", 12.),
            ("mode", 0.),
        ],
    );
    let mut fold = configured(
        "oxitone.bitcrush",
        &[
            ("bits", 12.),
            ("rateHz", 48000.),
            ("driveDb", 12.),
            ("mode", 1.),
        ],
    );
    let y_round = render(round.as_mut(), &tone, &tone, 128);
    let y_fold = render(fold.as_mut(), &tone, &tone, 128);
    let diff = y_round[0]
        .iter()
        .zip(&y_fold[0])
        .map(|(a, b)| (a - b).abs())
        .fold(0f32, f32::max);
    assert!(diff > 0.1, "fold mode should diverge from round: {diff}");

    let mut raw = configured("oxitone.bitcrush", &[("bits", 4.), ("rateHz", 4000.)]);
    let mut filtered = configured(
        "oxitone.bitcrush",
        &[("bits", 4.), ("rateHz", 4000.), ("lowpassHz", 1000.)],
    );
    let y_raw = render(raw.as_mut(), &tone, &tone, 128);
    let y_flt = render(filtered.as_mut(), &tone, &tone, 128);
    assert!(amplitude(&y_flt[0][2048..], 3600.) < amplitude(&y_raw[0][2048..], 3600.) * 0.35);
}

#[test]
fn delay_stereo_offset_saturation_and_modulation() {
    let mut impulse = vec![0.0f32; 4096];
    impulse[0] = 0.8;
    let mut inst = configured(
        "oxitone.delay",
        &[
            ("timeSeconds", 0.01),
            ("feedback", 0.0),
            ("stereoOffset", 0.25),
        ],
    );
    let out = render(inst.as_mut(), &impulse, &impulse, 128);
    let peak_l = out[0]
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap()
        .0;
    let peak_r = out[1]
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap()
        .0;
    assert_eq!(peak_l, 480);
    assert_eq!(peak_r, 600);

    let mut clean = configured(
        "oxitone.delay",
        &[
            ("timeSeconds", 0.005),
            ("feedback", 0.9),
            ("saturation", 0.),
        ],
    );
    let mut sat = configured(
        "oxitone.delay",
        &[
            ("timeSeconds", 0.005),
            ("feedback", 0.9),
            ("saturation", 1.),
        ],
    );
    let hot = sine(600., 1.2, 4096);
    let y_clean = render(clean.as_mut(), &hot, &hot, 128);
    let y_sat = render(sat.as_mut(), &hot, &hot, 128);
    assert!(rms(&y_sat[0][2048..]) < rms(&y_clean[0][2048..]) * 0.85);

    let tone = sine(1000., 0.4, 8192);
    let mut steady = configured("oxitone.delay", &[("timeSeconds", 0.02), ("modDepth", 0.)]);
    let mut modded = configured(
        "oxitone.delay",
        &[("timeSeconds", 0.02), ("modRateHz", 3.), ("modDepth", 0.8)],
    );
    let y_s = render(steady.as_mut(), &tone, &tone, 128);
    let y_m = render(modded.as_mut(), &tone, &tone, 128);
    let delta = y_s[0]
        .iter()
        .zip(&y_m[0])
        .map(|(a, b)| (a - b).abs())
        .fold(0f32, f32::max);
    assert!(delta > 0.05);
}

#[test]
fn gate_sidechain_filters_duck_flip_and_listen() {
    let sub = sine(80., 0.3, 8192);
    let hi = sine(3500., 0.3, 8192);

    let mut hp_gate = configured(
        "oxitone.gate",
        &[
            ("thresholdDb", -24.),
            ("attackMs", 0.5),
            ("sidechainHpHz", 1200.),
        ],
    );
    let out_sub = render(hp_gate.as_mut(), &sub, &sub, 128);
    hp_gate.reset();
    let out_hi = render(hp_gate.as_mut(), &hi, &hi, 128);
    assert!(rms(&out_sub[0][2048..]) < 1e-3);
    assert!(rms(&out_hi[0][2048..]) > rms(&hi[2048..]) * 0.9);

    let loud = sine(500., 0.5, 8192);
    let quiet = sine(500., 0.01, 8192);
    let mut ducker = configured(
        "oxitone.gate",
        &[
            ("thresholdDb", -20.),
            ("rangeDb", -24.),
            ("attackMs", 1.),
            ("flip", 1.),
        ],
    );
    let out_loud = render(ducker.as_mut(), &loud, &loud, 128);
    ducker.reset();
    let out_quiet = render(ducker.as_mut(), &quiet, &quiet, 128);
    assert!(rms(&out_loud[0][4096..]) < rms(&loud[4096..]) * 0.15);
    assert!((rms(&out_quiet[0][4096..]) - rms(&quiet[4096..])).abs() < 1e-3);

    let mut listen = configured("oxitone.gate", &[("sidechainHpHz", 1500.), ("listen", 1.)]);
    let monitored = render(listen.as_mut(), &sub, &sub, 128);
    assert!(rms(&monitored[0][2048..]) < rms(&sub[2048..]) * 0.1);
}

#[test]
fn pitch_shifter_supports_pitch_tune_hz_and_shift_hz_modes_with_constant_latency() {
    let input = sine(1000., 0.4, 48_000);

    // Mode 1: Tune Hz (440 Hz -> 880 Hz = +1 octave, 1000 Hz -> 2000 Hz).
    let mut tune = configured(
        "oxitone.pitch-shifter",
        &[("mode", 1.), ("sourceHz", 440.), ("targetHz", 880.)],
    );
    let latency = tune.latency_frames() as usize;
    assert_eq!(latency, 1208);
    let out_tune = render(tune.as_mut(), &input, &input, 128);
    assert!(amplitude(&out_tune[0][24_000..], 2000.) > 0.2);
    assert!(amplitude(&out_tune[0][24_000..], 1000.) < 0.02);

    // Tune Hz unison (sourceHz == targetHz) is an exact delayed identity.
    let mut tune_unity = configured(
        "oxitone.pitch-shifter",
        &[("mode", 1.), ("sourceHz", 440.), ("targetHz", 440.)],
    );
    let out_unity = render(tune_unity.as_mut(), &input, &input, 128);
    assert_eq!(&out_unity[0][latency..], &input[..input.len() - latency]);

    // Mode 2: Shift Hz (+200 Hz additive SSB: 1000 Hz -> 1200 Hz, suppressed 800 Hz image).
    let tone1k = sine(1000., 0.4, 48_000);
    let mut shift = configured("oxitone.pitch-shifter", &[("mode", 2.), ("shiftHz", 200.)]);
    assert_eq!(shift.latency_frames() as usize, latency);
    let out_shift = render(shift.as_mut(), &tone1k, &tone1k, 128);
    let shifted = amplitude(&out_shift[0][24_000..], 1200.);
    let image = amplitude(&out_shift[0][24_000..], 800.);
    assert!(
        shifted > 0.35 && image < shifted * 0.02,
        "shifted={shifted}, image={image}"
    );

    // Shift Hz at 0 Hz preserves exact PDC latency alignment.
    let mut shift_zero = configured("oxitone.pitch-shifter", &[("mode", 2.), ("shiftHz", 0.)]);
    let out_zero = render(shift_zero.as_mut(), &tone1k, &tone1k, 128);
    let max_err = out_zero[0][latency + 512..]
        .iter()
        .zip(&tone1k[512..tone1k.len() - latency])
        .map(|(a, b)| (a - b).abs())
        .fold(0f32, f32::max);
    assert!(max_err < 1e-4, "shiftHz=0 latency alignment err={max_err}");
}
