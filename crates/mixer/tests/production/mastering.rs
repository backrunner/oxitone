use super::common::*;
use oxitone_graph::{HostContext, ProcessContext};

#[test]
fn maximizer_pushes_loudness_and_bounds_true_peaks() {
    let mut input = sine(1000., 0.125, 24000);
    input[12001] = 6.0;
    input[12177] = -5.0;
    let right: Vec<_> = input.iter().map(|v| *v * 0.3).collect();
    let mut max = configured(
        "oxitone.maximizer",
        &[
            ("thresholdDb", -18.),
            ("ceilingDb", -1.),
            ("character", 0.75),
            ("stereoLink", 1.),
        ],
    );
    let out = render(max.as_mut(), &input, &right, 127);
    let mut meter = oxitone_mixer::TruePeakMeter::new(256);
    for (l, r) in out[0].chunks(256).zip(out[1].chunks(256)) {
        meter.add_block(l, r);
    }
    assert!(
        meter.true_peak() <= 10f32.powf(-1. / 20.) + 1e-4,
        "true_peak {} > ceiling {}",
        meter.true_peak(),
        10f32.powf(-1. / 20.)
    );
    assert!(rms(&out[0][4000..8000]) > rms(&input[4000..8000]) * 2.5);

    let mut clean_linked = configured(
        "oxitone.maximizer",
        &[
            ("thresholdDb", -18.),
            ("ceilingDb", -1.),
            ("character", 0.),
            ("stereoLink", 1.),
        ],
    );
    let linked_ratio = render(clean_linked.as_mut(), &input, &right, 127);
    assert!(linked_ratio[0]
        .iter()
        .zip(&linked_ratio[1])
        .all(|(a, b)| (*a * 0.3 - *b).abs() < 2e-5));

    let hot_l = sine(1000., 0.6, 24000);
    let quiet_r = sine(1000., 0.05, 24000);
    let mut linked = configured(
        "oxitone.maximizer",
        &[
            ("thresholdDb", -24.),
            ("ceilingDb", -6.),
            ("stereoLink", 1.),
        ],
    );
    let mut unlinked = configured(
        "oxitone.maximizer",
        &[
            ("thresholdDb", -24.),
            ("ceilingDb", -6.),
            ("stereoLink", 0.),
        ],
    );
    let linked_out = render(linked.as_mut(), &hot_l, &quiet_r, 128);
    let unlinked_out = render(unlinked.as_mut(), &hot_l, &quiet_r, 128);
    assert!(rms(&unlinked_out[1][12000..]) > rms(&linked_out[1][12000..]) * 1.4);
}

#[test]
fn balance_routes_inverts_pans_and_rotates_phase() {
    let left = sine(500., 0.4, 16000);
    let right = sine(700., 0.3, 16000);
    let mut bal = configured("oxitone.balance", &[("balance", -1.)]);
    let out = render(bal.as_mut(), &left, &right, 128);
    assert!(rms(&out[1][4000..]) < 1e-5);
    assert!((rms(&out[0][4000..]) - rms(&left[4000..])).abs() < 1e-4);

    let mut swap_inv = configured(
        "oxitone.balance",
        &[("channelMode", 1.), ("invertLeft", 1.)],
    );
    let out = render(swap_inv.as_mut(), &left, &right, 128);
    assert!(out[0][4000..]
        .iter()
        .zip(&right[4000..])
        .all(|(a, b)| (*a + *b).abs() < 1e-6));
    assert!(out[1][4000..]
        .iter()
        .zip(&left[4000..])
        .all(|(a, b)| (*a - *b).abs() < 1e-6));

    let mut phase = configured("oxitone.balance", &[("phaseAmount", 1.), ("phaseHz", 500.)]);
    let out = render(phase.as_mut(), &left, &left, 128);
    assert!((rms(&out[0][8000..]) - rms(&left[8000..])).abs() < 0.01);
    let diff: Vec<_> = out[0][8000..]
        .iter()
        .zip(&left[8000..])
        .map(|(a, b)| a - b)
        .collect();
    assert!(rms(&diff) > 0.1);
}

#[test]
fn balance_phase_amount_preserves_rms_and_inverts_between_polarities() {
    let mono = sine(500., 0.4, 16000);
    let mut pos = configured(
        "oxitone.balance",
        &[("phaseAmount", 0.5), ("phaseHz", 500.)],
    );
    let mut neg = configured(
        "oxitone.balance",
        &[("phaseAmount", -0.5), ("phaseHz", 500.)],
    );
    let out_pos = render(pos.as_mut(), &mono, &mono, 128);
    let out_neg = render(neg.as_mut(), &mono, &mono, 128);
    let in_rms = rms(&mono[8000..]);
    assert!((rms(&out_pos[0][8000..]) - in_rms).abs() < 0.01);
    assert!((rms(&out_neg[1][8000..]) - in_rms).abs() < 0.01);
    let pos_diff: Vec<_> = out_pos[0][8000..]
        .iter()
        .zip(&out_pos[1][8000..])
        .map(|(l, r)| l - r)
        .collect();
    assert!(rms(&pos_diff) > 0.1);
    assert!(out_pos[0][8000..]
        .iter()
        .zip(&out_neg[1][8000..])
        .all(|(a, b)| (*a - *b).abs() < 1e-6));
    assert!(out_pos[1][8000..]
        .iter()
        .zip(&out_neg[0][8000..])
        .all(|(a, b)| (*a - *b).abs() < 1e-6));
}

#[test]
fn transient_shaper_respects_silent_and_hot_external_sidechain() {
    let main = sine(1000., 0.25, 2048);
    let silent_sc = vec![0.0f32; 2048];
    let mut hot_sc = vec![0.0f32; 512];
    hot_sc.extend(sine(1000., 0.9, 1536));
    let mut silent = configured(
        "oxitone.transient-shaper",
        &[
            ("attackDb", 18.),
            ("sustainDb", -18.),
            ("attackMs", 1.),
            ("releaseMs", 50.),
        ],
    );
    let mut driven = configured(
        "oxitone.transient-shaper",
        &[
            ("attackDb", 18.),
            ("sustainDb", -18.),
            ("attackMs", 1.),
            ("releaseMs", 50.),
        ],
    );
    let run_sc = |inst: &mut dyn oxitone_graph::PluginInstance, sc: &[f32]| {
        let mut out = [vec![0.; main.len()], vec![0.; main.len()]];
        let [out_l, out_r] = &mut out;
        for start in (0..main.len()).step_by(128) {
            let end = (start + 128).min(main.len());
            inst.process(&mut ProcessContext {
                frames: end - start,
                sample_rate: RATE,
                inputs: &[&main[start..end], &main[start..end]],
                outputs: &mut [&mut out_l[start..end], &mut out_r[start..end]],
                note_events: &[],
                parameter_events: &[],
                sidechain: Some(&[&sc[start..end], &sc[start..end]]),
                transport: None,
            });
        }
        out
    };
    let silent_out = run_sc(silent.as_mut(), &silent_sc);
    let hot_out = run_sc(driven.as_mut(), &hot_sc);
    assert!(silent_out[0]
        .iter()
        .zip(&main)
        .all(|(a, b)| (*a - *b).abs() < 1e-5));
    assert!(rms(&hot_out[0][512..1024]) > rms(&silent_out[0][512..1024]) * 1.5);
}

#[test]
fn maximizer_and_exciter_handle_oversized_blocks_beyond_max_block_size() {
    for (id, params) in [
        ("oxitone.maximizer", &[("character", 0.6)][..]),
        (
            "oxitone.exciter",
            &[("highAmount", 0.8), ("highDriveDb", 12.)][..],
        ),
        ("oxitone.tape", &[("headBumpDb", 3.), ("hfComp", 0.5)][..]),
        ("oxitone.warmth", &[("driveDb", 9.)][..]),
        ("oxitone.bass-enhancer", &[("harmonics", 0.7)][..]),
    ] {
        let plugin = oxitone_mixer::builtin_effect_plugins()
            .into_iter()
            .find(|p| p.descriptor().plugin_id == id)
            .unwrap();
        let mut instance = plugin.create(&HostContext {
            sample_rate: RATE,
            max_block_size: 128,
        });
        instance.prepare(RATE, 128);
        set(instance.as_mut(), params);
        instance.reset();
        let input = sine(4000., 0.35, 512);
        let out = render(instance.as_mut(), &input, &input, 512);
        assert!(out[0].iter().chain(&out[1]).all(|x| x.is_finite()), "{id}");
        assert!(rms(&out[0][384..512]) > 0.01, "{id} trailing frames");
    }
}

#[test]
fn de_esser_attenuates_sibilance_while_preserving_fundamentals() {
    let low = sine(250., 0.35, 24000);
    let sib = sine(6500., 0.45, 24000);
    let mix: Vec<_> = low.iter().zip(&sib).map(|(a, b)| a + b).collect();
    let mut split = configured(
        "oxitone.de-esser",
        &[
            ("frequencyHz", 6500.),
            ("thresholdDb", -24.),
            ("maxReductionDb", 12.),
            ("mode", 0.),
        ],
    );
    let split_out = render(split.as_mut(), &mix, &mix, 128);
    assert!(amplitude(&split_out[0][12000..], 6500.) < amplitude(&mix[12000..], 6500.) * 0.45);
    assert!(amplitude(&split_out[0][12000..], 250.) > amplitude(&mix[12000..], 250.) * 0.9);

    let mut wide = configured(
        "oxitone.de-esser",
        &[
            ("frequencyHz", 6500.),
            ("thresholdDb", -24.),
            ("maxReductionDb", 12.),
            ("mode", 1.),
        ],
    );
    let wide_out = render(wide.as_mut(), &mix, &mix, 128);
    assert!(amplitude(&wide_out[0][12000..], 250.) < amplitude(&mix[12000..], 250.) * 0.6);

    let mut listen = configured(
        "oxitone.de-esser",
        &[("frequencyHz", 6500.), ("listen", 1.)],
    );
    let listen_out = render(listen.as_mut(), &mix, &mix, 128);
    assert!(amplitude(&listen_out[0][12000..], 6500.) > 0.35);
    assert!(amplitude(&listen_out[0][12000..], 250.) < 0.03);
}

#[test]
fn exciter_adds_high_harmonics_without_mud_or_noise_floor() {
    let bass = sine(300., 0.4, 24000);
    let mut ex = configured(
        "oxitone.exciter",
        &[
            ("highHz", 2500.),
            ("lowAmount", 0.),
            ("midAmount", 0.),
            ("highDriveDb", 24.),
            ("highAmount", 0.7),
        ],
    );
    let bass_out = render(ex.as_mut(), &bass, &bass, 128);
    assert!(amplitude(&bass_out[0][12000..], 900.) < 0.005);

    ex.reset();
    let treble = sine(4500., 0.35, 24000);
    let treble_out = render(ex.as_mut(), &treble, &treble, 128);
    assert!(amplitude(&treble_out[0][12000..], 9000.) > 0.01);
    assert!(amplitude(&treble_out[0][12000..], 13500.) > 0.005);

    ex.reset();
    assert_eq!(
        render(ex.as_mut(), &vec![0.; 4096], &vec![0.; 4096], 128),
        [vec![0.; 4096], vec![0.; 4096]]
    );
}
