use super::common::*;

#[test]
fn warmth_generates_even_harmonics_shapes_body_and_aligns_latency() {
    let tone = sine(300., 0.35, 24000);
    let mut triode = configured(
        "oxitone.warmth",
        &[
            ("character", 0.),
            ("driveDb", 18.),
            ("bodyDb", 0.),
            ("silk", 0.),
            ("amount", 1.),
        ],
    );
    let t_out = render(triode.as_mut(), &tone, &tone, 128);
    assert!(amplitude(&t_out[0][12000..], 600.) > 0.02);

    let mut dry = configured("oxitone.warmth", &[("amount", 0.)]);
    assert_eq!(dry.latency_frames(), 24);
    let mut imp = vec![0.0f32; 512];
    imp[0] = 0.5;
    let d_out = render(dry.as_mut(), &imp, &imp, 128);
    assert!((d_out[0][24] - 0.5).abs() < 1e-6);

    let sub = sine(80., 0.25, 24000);
    let mut body = configured(
        "oxitone.warmth",
        &[
            ("driveDb", 0.),
            ("bodyDb", 6.),
            ("bodyHz", 250.),
            ("amount", 1.),
        ],
    );
    let b_out = render(body.as_mut(), &sub, &sub, 128);
    assert!(rms(&b_out[0][12000..]) > rms(&sub[12000..]) * 1.6);
}

#[test]
fn bass_enhancer_synthesizes_harmonics_and_cuts_subsonic_rumble() {
    let bass = sine(55., 0.35, 24000);
    let mut enh = configured(
        "oxitone.bass-enhancer",
        &[
            ("frequencyHz", 100.),
            ("harmonics", 0.8),
            ("driveDb", 18.),
            ("character", -0.8),
            ("subAmount", 0.),
            ("dryLow", 0.),
        ],
    );
    let out = render(enh.as_mut(), &bass, &bass, 128);
    assert!(amplitude(&out[0][12000..], 110.) > 0.02);
    assert!(amplitude(&out[0][12000..], 165.) > 0.005);
    assert!(amplitude(&out[0][12000..], 55.) < 0.05);

    let rumble = sine(18., 0.4, 24000);
    let mut cut = configured(
        "oxitone.bass-enhancer",
        &[("rumbleHz", 50.), ("harmonics", 0.)],
    );
    let r_out = render(cut.as_mut(), &rumble, &rumble, 128);
    assert!(rms(&r_out[0][12000..]) < rms(&rumble[12000..]) * 0.15);
}

#[test]
fn bass_contour_shapes_pultec_curve_sub_mono_and_solo() {
    let low_l = sine(55., 0.3, 24000);
    let low_r: Vec<f32> = low_l.iter().map(|v| -*v).collect();
    let high = sine(2500., 0.3, 24000);
    let mix_l: Vec<f32> = low_l.iter().zip(&high).map(|(a, b)| a + b).collect();
    let mix_r: Vec<f32> = low_r.iter().zip(&high).map(|(a, b)| a + b).collect();

    let mut solo = configured(
        "oxitone.bass-contour",
        &[
            ("crossoverHz", 180.),
            ("monoStrength", 1.),
            ("listenLow", 1.),
        ],
    );
    let s_out = render(solo.as_mut(), &mix_l, &mix_r, 128);
    assert!(amplitude(&s_out[0][12000..], 2500.) < 0.005);
    let s_side: Vec<f32> = s_out[0][12000..]
        .iter()
        .zip(&s_out[1][12000..])
        .map(|(l, r)| (l - r) * 0.5)
        .collect();
    assert!(rms(&s_side) < 1e-5);

    let sub = sine(40., 0.3, 24000);
    let mut boost = configured(
        "oxitone.bass-contour",
        &[
            ("contourHz", 90.),
            ("boostDb", 9.),
            ("cutDb", 0.),
            ("monoStrength", 0.),
        ],
    );
    let b_out = render(boost.as_mut(), &sub, &sub, 128);
    assert!(rms(&b_out[0][12000..]) > rms(&sub[12000..]) * 2.0);
}

#[test]
fn tape_machine_adds_head_bump_bias_even_harmonics_and_crosstalk() {
    let sub = sine(70., 0.25, 24000);
    let mut flat = configured(
        "oxitone.tape",
        &[
            ("driveDb", 0.),
            ("headBumpDb", 0.),
            ("wow", 0.),
            ("flutter", 0.),
        ],
    );
    let mut bump = configured(
        "oxitone.tape",
        &[
            ("driveDb", 0.),
            ("headBumpDb", 6.),
            ("headBumpHz", 70.),
            ("wow", 0.),
            ("flutter", 0.),
        ],
    );
    let f_out = render(flat.as_mut(), &sub, &sub, 128);
    let b_out = render(bump.as_mut(), &sub, &sub, 128);
    assert!(rms(&b_out[0][12000..]) > rms(&f_out[0][12000..]) * 1.6);

    let mid = sine(500., 0.35, 24000);
    let mut biased = configured(
        "oxitone.tape",
        &[
            ("driveDb", 12.),
            ("bias", 0.9),
            ("wow", 0.),
            ("flutter", 0.),
        ],
    );
    let bi_out = render(biased.as_mut(), &mid, &mid, 128);
    assert!(amplitude(&bi_out[0][12000..], 1000.) > 0.01);

    let left = sine(1000., 0.3, 16000);
    let right = vec![0.0f32; 16000];
    let mut xtalk = configured(
        "oxitone.tape",
        &[("crosstalk", 0.2), ("wow", 0.), ("flutter", 0.)],
    );
    let x_out = render(xtalk.as_mut(), &left, &right, 128);
    assert!(rms(&x_out[1][8000..]) > 0.02);
}
