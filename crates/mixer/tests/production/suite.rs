use super::common::*;

#[test]
fn filter_notch_allpass_and_24db_slope_behave_accurately() {
    let tone = sine(1500., 0.5, 24000);
    let mut notch = configured(
        "oxitone.filter",
        &[("mode", 3.), ("cutoffHz", 1500.), ("resonance", 2.)],
    );
    let out = render(notch.as_mut(), &tone, &tone, 128);
    assert!(amplitude(&out[0][12000..], 1500.) < 0.02);
    let wings = sine(200., 0.5, 24000);
    notch.reset();
    let wing_out = render(notch.as_mut(), &wings, &wings, 128);
    assert!(amplitude(&wing_out[0][12000..], 200.) > 0.45);

    let high = sine(4000., 0.5, 24000);
    let mut lp12 = configured("oxitone.filter", &[("cutoffHz", 500.), ("slope", 0.)]);
    let mut lp24 = configured("oxitone.filter", &[("cutoffHz", 500.), ("slope", 1.)]);
    let out12 = render(lp12.as_mut(), &high, &high, 128);
    let out24 = render(lp24.as_mut(), &high, &high, 128);
    assert!(rms(&out24[0][12000..]) < rms(&out12[0][12000..]) * 0.05);

    let mid = sine(1000., 0.4, 24000);
    let mut ap = configured("oxitone.filter", &[("mode", 4.), ("cutoffHz", 1000.)]);
    let ap_out = render(ap.as_mut(), &mid, &mid, 128);
    assert!((rms(&ap_out[0][12000..]) - rms(&mid[12000..])).abs() < 0.01);
    let diff: Vec<_> = ap_out[0][12000..]
        .iter()
        .zip(&mid[12000..])
        .map(|(a, b)| a - b)
        .collect();
    assert!(rms(&diff) > 0.2);
}

#[test]
fn chorus_feedback_and_stereo_width_control_image() {
    let input = sine(440., 0.4, 24000);
    let mut mono = configured("oxitone.chorus", &[("width", 0.)]);
    let mono_out = render(mono.as_mut(), &input, &input, 128);
    assert!(mono_out[0]
        .iter()
        .zip(&mono_out[1])
        .all(|(l, r)| (l - r).abs() < 1e-6));

    let mut norm = configured("oxitone.chorus", &[("width", 1.)]);
    let mut wide = configured("oxitone.chorus", &[("width", 2.)]);
    let norm_out = render(norm.as_mut(), &input, &input, 128);
    let wide_out = render(wide.as_mut(), &input, &input, 128);
    let side_rms = |o: &[Vec<f32>; 2]| {
        let s: Vec<_> = o[0][12000..]
            .iter()
            .zip(&o[1][12000..])
            .map(|(l, r)| (l - r) * 0.5)
            .collect();
        rms(&s)
    };
    assert!(side_rms(&wide_out) > side_rms(&norm_out) * 1.8);

    let mut impulse = vec![0.; 8192];
    impulse[0] = 1.;
    let mut no_fb = configured(
        "oxitone.chorus",
        &[("delayMs", 10.), ("depth", 0.), ("feedback", 0.)],
    );
    let mut fb = configured(
        "oxitone.chorus",
        &[("delayMs", 10.), ("depth", 0.), ("feedback", 0.75)],
    );
    let no_fb_out = render(no_fb.as_mut(), &impulse, &impulse, 128);
    let fb_out = render(fb.as_mut(), &impulse, &impulse, 128);
    assert_eq!(rms(&no_fb_out[0][1500..4000]), 0.0);
    assert!(rms(&fb_out[0][1500..4000]) > 0.003);
}

#[test]
fn transient_shaper_separates_attack_and_sustain_without_raising_silence() {
    let mut signal = vec![0.; 16000];
    for (i, sample) in signal.iter_mut().enumerate() {
        if (2000..2480).contains(&i) {
            *sample = 0.35 * (std::f64::consts::TAU * 1000. * i as f64 / RATE).sin() as f32;
        } else if (2480..12000).contains(&i) {
            *sample = 0.08 * (std::f64::consts::TAU * 1000. * i as f64 / RATE).sin() as f32;
        }
    }
    let mut base = configured("oxitone.transient-shaper", &[]);
    let dry = render(base.as_mut(), &signal, &signal, 128);
    let mut atk = configured("oxitone.transient-shaper", &[("attackDb", 12.)]);
    let atk_out = render(atk.as_mut(), &signal, &signal, 128);
    let mut sus = configured("oxitone.transient-shaper", &[("sustainDb", 12.)]);
    let sus_out = render(sus.as_mut(), &signal, &signal, 128);
    assert!(rms(&atk_out[0][2000..2480]) > rms(&dry[0][2000..2480]) * 1.3);
    assert!(rms(&sus_out[0][4000..10000]) > rms(&dry[0][4000..10000]) * 1.4);
    atk.reset();
    assert_eq!(
        render(atk.as_mut(), &vec![0.; 4096], &vec![0.; 4096], 128),
        [vec![0.; 4096], vec![0.; 4096]]
    );
}

#[test]
fn auto_pan_alternates_stereo_and_protects_bass() {
    let input = sine(1000., 0.4, 24000);
    let mut pan = configured(
        "oxitone.auto-pan",
        &[
            ("rateSeconds", 0.2),
            ("depth", 1.),
            ("stereoPhase", 0.5),
            ("bassBypassHz", 20.),
        ],
    );
    let out = render(pan.as_mut(), &input, &input, 128);
    let peak_l = rms(&out[0][1800..3000]);
    let dip_r = rms(&out[1][1800..3000]);
    assert!(peak_l > dip_r * 4.);

    let mut trem = configured(
        "oxitone.auto-pan",
        &[("rateSeconds", 0.2), ("depth", 1.), ("stereoPhase", 0.)],
    );
    let trem_out = render(trem.as_mut(), &input, &input, 128);
    assert_eq!(trem_out[0], trem_out[1]);

    let sub = sine(40., 0.4, 24000);
    let mut protected = configured(
        "oxitone.auto-pan",
        &[
            ("rateSeconds", 0.2),
            ("depth", 1.),
            ("stereoPhase", 0.5),
            ("bassBypassHz", 250.),
        ],
    );
    let sub_out = render(protected.as_mut(), &sub, &sub, 128);
    let diff: Vec<_> = sub_out[0][12000..]
        .iter()
        .zip(&sub_out[1][12000..])
        .map(|(a, b)| a - b)
        .collect();
    assert!(rms(&diff) < 0.05);
}
