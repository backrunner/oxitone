use super::common::*;
use oxitone_graph::ProcessContext;

#[test]
fn stereo_imager_splits_band_widths_and_stereoizes_mono_compatibly() {
    let low = sine(60., 0.3, 16000);
    let high = sine(6000., 0.3, 16000);
    let in_l: Vec<f32> = low.iter().zip(&high).map(|(a, b)| a + b).collect();
    let in_r: Vec<f32> = low
        .iter()
        .zip(&high)
        .map(|(a, b)| a * 0.4 + b * 0.4)
        .collect();
    let mut imager = configured(
        "oxitone.stereo-imager",
        &[
            ("lowHz", 250.),
            ("lowWidth", 0.),
            ("highWidth", 1.8),
            ("stereoize", 0.),
        ],
    );
    let out = render(imager.as_mut(), &in_l, &in_r, 128);
    let side_low: Vec<f32> = out[0][8000..]
        .iter()
        .zip(&out[1][8000..])
        .map(|(l, r)| (l - r) * 0.5)
        .collect();
    assert!(amplitude(&side_low, 60.) < 0.002);
    assert!(amplitude(&side_low, 6000.) > 0.14);

    let mono_hi = sine(4000., 0.3, 16000);
    let mut base_img = configured(
        "oxitone.stereo-imager",
        &[("highWidth", 1.), ("stereoize", 0.)],
    );
    let mut widen = configured(
        "oxitone.stereo-imager",
        &[("highWidth", 1.), ("stereoize", 0.9), ("stereoizeMs", 7.)],
    );
    let base_out = render(base_img.as_mut(), &mono_hi, &mono_hi, 128);
    let st_out = render(widen.as_mut(), &mono_hi, &mono_hi, 128);
    let st_mid: Vec<f32> = st_out[0]
        .iter()
        .zip(&st_out[1])
        .map(|(l, r)| (l + r) * 0.5)
        .collect();
    let base_mid: Vec<f32> = base_out[0]
        .iter()
        .zip(&base_out[1])
        .map(|(l, r)| (l + r) * 0.5)
        .collect();
    let st_side: Vec<f32> = st_out[0][8000..]
        .iter()
        .zip(&st_out[1][8000..])
        .map(|(l, r)| (l - r) * 0.5)
        .collect();
    assert!(rms(&st_side) > 0.03);
    assert!((rms(&st_mid[8000..]) - rms(&mono_hi[8000..])).abs() < 5e-4);
    assert!(st_mid[8000..]
        .iter()
        .zip(&base_mid[8000..])
        .all(|(a, b)| (a - b).abs() < 1e-6));
}

#[test]
fn dynamic_eq_cuts_above_threshold_and_honors_external_sidechain() {
    let quiet = sine(1000., 0.02, 24000);
    let loud = sine(1000., 0.6, 24000);
    let mut cut_eq = configured(
        "oxitone.dynamic-eq",
        &[
            ("band2.freqHz", 1000.),
            ("band2.q", 2.),
            ("band2.dynDb", -12.),
            ("band2.thresholdDb", -18.),
        ],
    );
    let q_out = render(cut_eq.as_mut(), &quiet, &quiet, 128);
    assert!((rms(&q_out[0][12000..]) - rms(&quiet[12000..])).abs() < 1e-4);

    cut_eq.reset();
    let l_out = render(cut_eq.as_mut(), &loud, &loud, 128);
    assert!(rms(&l_out[0][12000..]) < rms(&loud[12000..]) * 0.5);

    let main = sine(1000., 0.4, 8192);
    let silent_sc = vec![0.0f32; 8192];
    let hot_sc = sine(1000., 0.8, 8192);
    let run_sc = |sc: &[f32]| {
        let mut eq = configured(
            "oxitone.dynamic-eq",
            &[
                ("band2.freqHz", 1000.),
                ("band2.dynDb", 10.),
                ("band2.thresholdDb", -18.),
            ],
        );
        let mut out = [vec![0.; main.len()], vec![0.; main.len()]];
        let [ol, or] = &mut out;
        for start in (0..main.len()).step_by(128) {
            let end = (start + 128).min(main.len());
            eq.process(&mut ProcessContext {
                frames: end - start,
                sample_rate: RATE,
                inputs: &[&main[start..end], &main[start..end]],
                outputs: &mut [&mut ol[start..end], &mut or[start..end]],
                note_events: &[],
                parameter_events: &[],
                sidechain: Some(&[&sc[start..end], &sc[start..end]]),
                transport: None,
            });
        }
        out
    };
    let s_out = run_sc(&silent_sc);
    let h_out = run_sc(&hot_sc);
    assert!((rms(&s_out[0][4000..]) - rms(&main[4000..])).abs() < 1e-4);
    assert!(rms(&h_out[0][4000..]) > rms(&s_out[0][4000..]) * 1.6);
}

#[test]
fn multiband_transient_shapes_low_and_high_bands_independently() {
    let mut sig = vec![0.0f32; 16000];
    for (i, s) in sig.iter_mut().enumerate() {
        let env = if i < 2000 {
            0.05
        } else if i < 2800 {
            0.35
        } else {
            0.12
        };
        let l = (std::f64::consts::TAU * 80. * i as f64 / RATE).sin() as f32;
        let h = (std::f64::consts::TAU * 6000. * i as f64 / RATE).sin() as f32;
        *s = env * (l + h);
    }
    let mut base = configured("oxitone.multiband-transient", &[]);
    let mut low_atk = configured("oxitone.multiband-transient", &[("lowAttackDb", 12.)]);
    let mut high_sus = configured("oxitone.multiband-transient", &[("highSustainDb", -12.)]);
    let b_out = render(base.as_mut(), &sig, &sig, 128);
    let l_out = render(low_atk.as_mut(), &sig, &sig, 128);
    let h_out = render(high_sus.as_mut(), &sig, &sig, 128);
    assert!(amplitude(&l_out[0][2050..2500], 80.) > amplitude(&b_out[0][2050..2500], 80.) * 1.4);
    assert!(
        amplitude(&l_out[0][2050..2500], 6000.) < amplitude(&b_out[0][2050..2500], 6000.) * 1.1
    );
    assert!(
        amplitude(&h_out[0][6000..12000], 6000.) < amplitude(&b_out[0][6000..12000], 6000.) * 0.75
    );
}

#[test]
fn spectral_balancer_tames_resonance_respects_focus_and_outputs_delta() {
    let res = sine(2500., 0.4, 48000);
    let low = sine(160., 0.2, 48000);
    let mix: Vec<f32> = res.iter().zip(&low).map(|(a, b)| a + b).collect();
    let mut tame = configured(
        "oxitone.spectral-balancer",
        &[
            ("amount", 0.9),
            ("crestDb", 2.),
            ("speed", 0.9),
            ("focusLowHz", 500.),
            ("focusHighHz", 12000.),
        ],
    );
    let out = render(tame.as_mut(), &mix, &mix, 128);
    assert!(amplitude(&out[0][32000..], 2500.) < amplitude(&mix[32000..], 2500.) * 0.7);
    assert!((amplitude(&out[0][32000..], 160.) - amplitude(&mix[32000..], 160.)).abs() < 0.02);

    let mut delta = configured(
        "oxitone.spectral-balancer",
        &[
            ("amount", 0.9),
            ("crestDb", 2.),
            ("speed", 0.9),
            ("delta", 1.),
        ],
    );
    let d_out = render(delta.as_mut(), &mix, &mix, 128);
    assert!(amplitude(&d_out[0][32000..], 2500.) > 0.04);

    delta.reset();
    let zero = render(delta.as_mut(), &vec![0.; 2048], &vec![0.; 2048], 128);
    assert!(zero.iter().flatten().all(|x| *x == 0.));
}

#[test]
fn bus_compressor_and_three_band_exciter_behave_accurately() {
    let sub = sine(35., 0.7, 24000);
    let mid = sine(1000., 0.5, 24000);
    let mut hp_bus = configured(
        "oxitone.bus-compressor",
        &[
            ("thresholdDb", -20.),
            ("ratio", 4.),
            ("sidechainHpHz", 150.),
        ],
    );
    let sub_out = render(hp_bus.as_mut(), &sub, &sub, 128);
    assert!((rms(&sub_out[0][12000..]) - rms(&sub[12000..])).abs() < 0.02);

    hp_bus.reset();
    let mid_out = render(hp_bus.as_mut(), &mid, &mid, 128);
    assert!(rms(&mid_out[0][12000..]) < rms(&mid[12000..]) * 0.7);

    let mut par = configured(
        "oxitone.bus-compressor",
        &[("thresholdDb", -40.), ("ratio", 10.), ("parallelMix", 0.)],
    );
    let par_out = render(par.as_mut(), &mid, &mid, 128);
    assert!(par_out[0]
        .iter()
        .zip(&mid)
        .all(|(a, b)| (a - b).abs() < 1e-6));

    let low_sine = sine(90., 0.35, 24000);
    let mut ex_low = configured(
        "oxitone.exciter",
        &[
            ("lowHz", 250.),
            ("lowDriveDb", 24.),
            ("lowAmount", 0.8),
            ("midAmount", 0.),
            ("highAmount", 0.),
        ],
    );
    let ex_out = render(ex_low.as_mut(), &low_sine, &low_sine, 128);
    assert!(amplitude(&ex_out[0][12000..], 180.) > 0.01);
}
