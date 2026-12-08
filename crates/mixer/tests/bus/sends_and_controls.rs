use oxitone_mixer::MixerEngine;

use crate::common::{bus, effect, plain, registry, render, rms, send, BusSpec, BLOCK, SR};

#[test]
fn compressor_uses_self_detector_unless_an_external_route_exists() {
    let mut destination = plain("mix_bus");
    destination.inserts.push(effect(
        "oxitone.compressor",
        &[("thresholdDb", -30.), ("ratio", 10.), ("attackMs", 1.)],
    ));
    let mut own =
        MixerEngine::build(SR, BLOCK as u32, &[destination.clone()], &registry()).unwrap();
    let compressed = render(&mut own, 120, &|_| vec![("mix_bus", 0.5)]);
    let mut detector = plain("mix_detector");
    detector.master_send_ratio = Some(0.);
    detector.sends.push(send("mix_bus", 1., true, true));
    let mut external =
        MixerEngine::build(SR, BLOCK as u32, &[destination, detector], &registry()).unwrap();
    let untouched = render(&mut external, 120, &|_| vec![("mix_bus", 0.5)]);
    let energy = |x: &[f32]| x[x.len() / 2..].iter().map(|v| v * v).sum::<f32>();
    assert!(energy(&compressed) < energy(&untouched) * 0.1);
}

#[test]
fn pre_fader_send_independent_of_level_post_fader_follows_it() {
    let registry = registry();
    let mut pre_engine = MixerEngine::build(
        SR,
        BLOCK as u32,
        &[
            bus(BusSpec {
                id: "a",
                level: Some(0.0),
                sends: vec![send("b", 1.0, true, false)],
                inserts: vec![],
                master_send_ratio: Some(0.0),
                mute: None,
                solo: None,
            }),
            plain("b"),
        ],
        &registry,
    )
    .unwrap();
    let pre = render(&mut pre_engine, 8, &|_| vec![("a", 0.5)]);
    let pre_rms = rms(&pre[BLOCK * 4..]);

    let mut post_engine = MixerEngine::build(
        SR,
        BLOCK as u32,
        &[
            bus(BusSpec {
                id: "a",
                level: Some(0.0),
                sends: vec![send("b", 1.0, false, false)],
                inserts: vec![],
                master_send_ratio: Some(0.0),
                mute: None,
                solo: None,
            }),
            plain("b"),
        ],
        &registry,
    )
    .unwrap();
    let post = render(&mut post_engine, 8, &|_| vec![("a", 0.5)]);
    let post_rms = rms(&post[BLOCK * 4..]);

    assert!(pre_rms > 0.05, "pre-fader send passes: {pre_rms}");
    assert!(post_rms < 1e-6, "post-fader send silenced: {post_rms}");
}

#[test]
fn master_send_ratio_scales_master_contribution() {
    let registry = registry();
    let mut engine = MixerEngine::build(SR, BLOCK as u32, &[plain("a")], &registry).unwrap();
    let full = render(&mut engine, 4, &|_| vec![("a", 0.5)]);
    engine.set_master_send_ratio("a", 0.5).unwrap();
    let half = render(&mut engine, 4, &|_| vec![("a", 0.5)]);
    engine.set_master_send_ratio("a", 0.0).unwrap();
    let none = render(&mut engine, 4, &|_| vec![("a", 0.5)]);
    let full_rms = rms(&full);
    let half_rms = rms(&half);
    assert!(full_rms > 0.15, "full {full_rms}");
    assert!(
        (half_rms - full_rms * 0.5).abs() < 0.02,
        "half {half_rms} vs full {full_rms}"
    );
    assert!(none.iter().all(|&x| x == 0.0), "ratio 0 is silent");
}

#[test]
fn mute_silences_and_solo_is_a_monitoring_policy() {
    let registry = registry();
    let specs = || vec![plain("a"), plain("b")];
    let mut engine = MixerEngine::build(SR, BLOCK as u32, &specs(), &registry).unwrap();
    engine.set_mute("a", true).unwrap();
    let muted = render(&mut engine, 4, &|_| vec![("a", 0.5), ("b", 0.25)]);
    let mut solo_engine = MixerEngine::build(SR, BLOCK as u32, &specs(), &registry).unwrap();
    solo_engine.set_respect_solo(true);
    solo_engine.set_solo("a", true).unwrap();
    let soloed = render(&mut solo_engine, 4, &|_| vec![("a", 0.5), ("b", 0.25)]);
    let mut export_engine = MixerEngine::build(SR, BLOCK as u32, &specs(), &registry).unwrap();
    export_engine.set_solo("a", true).unwrap();
    let exported = render(&mut export_engine, 4, &|_| vec![("a", 0.5), ("b", 0.25)]);

    let muted_rms = rms(&muted[BLOCK..BLOCK * 2]);
    let soloed_rms = rms(&soloed[BLOCK..BLOCK * 2]);
    let exported_rms = rms(&exported[BLOCK..BLOCK * 2]);
    let b_only = 0.25 / 2f64.sqrt();
    let a_only = 0.5 / 2f64.sqrt();
    assert!((muted_rms - b_only).abs() < 0.02, "muted {muted_rms}");
    assert!((soloed_rms - a_only).abs() < 0.02, "soloed {soloed_rms}");
    assert!(
        exported_rms > a_only,
        "export ignores solo by default: {exported_rms}"
    );
}

#[test]
fn send_ratio_parameter_scales_send() {
    let registry = registry();
    let specs = || {
        vec![
            bus(BusSpec {
                id: "a",
                level: None,
                sends: vec![send("b", 1.0, false, false)],
                inserts: vec![],
                master_send_ratio: Some(0.0),
                mute: None,
                solo: None,
            }),
            plain("b"),
        ]
    };
    let mut full = MixerEngine::build(SR, BLOCK as u32, &specs(), &registry).unwrap();
    let full_out = render(&mut full, 4, &|_| vec![("a", 0.5)]);
    let mut quarter = MixerEngine::build(SR, BLOCK as u32, &specs(), &registry).unwrap();
    quarter.set_send_ratio("a", "b", 0.25).unwrap();
    let quarter_out = render(&mut quarter, 4, &|_| vec![("a", 0.5)]);
    let full_rms = rms(&full_out);
    let quarter_rms = rms(&quarter_out);
    assert!(
        (quarter_rms - full_rms * 0.25).abs() < 0.02,
        "quarter {quarter_rms} vs full {full_rms}"
    );
}
