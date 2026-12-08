use oxitone_mixer::{ChannelInput, MixerEngine};

use crate::common::{bus, effect, plain, registry, render, rms, send, BusSpec, BLOCK, SR};

#[test]
fn sidechain_send_drives_detector_not_audio_sum() {
    let registry = registry();
    let specs = vec![
        bus(BusSpec {
            id: "key",
            level: None,
            sends: vec![send("b", 1.0, false, true)],
            inserts: vec![],
            master_send_ratio: Some(0.0),
            mute: None,
            solo: None,
        }),
        bus(BusSpec {
            id: "b",
            level: None,
            sends: vec![],
            inserts: vec![effect(
                "oxitone.compressor",
                &[
                    ("thresholdDb", -40.0),
                    ("ratio", 20.0),
                    ("attackMs", 0.1),
                    ("releaseMs", 50.0),
                ],
            )],
            master_send_ratio: Some(1.0),
            mute: None,
            solo: None,
        }),
    ];
    let mut ducked = MixerEngine::build(SR, BLOCK as u32, &specs, &registry).unwrap();
    let with_key = render(&mut ducked, 16, &|_| vec![("key", 1.0), ("b", 0.25)]);
    let mut open = MixerEngine::build(SR, BLOCK as u32, &specs, &registry).unwrap();
    let without_key = render(&mut open, 16, &|_| vec![("b", 0.25)]);
    let tail = BLOCK * 8;
    let ducked_rms = rms(&with_key[with_key.len() - tail..]);
    let open_rms = rms(&without_key[without_key.len() - tail..]);
    assert!(
        ducked_rms < open_rms * 0.7,
        "sidechain ducks b: {ducked_rms} vs {open_rms}"
    );
    assert!(
        ducked_rms < 0.2,
        "sidechain audio must not enter the sum: {ducked_rms}"
    );
}

#[test]
fn pdc_aligns_parallel_paths_sample_exactly() {
    let registry = registry();
    let make = || {
        MixerEngine::build(
            SR,
            BLOCK as u32,
            &[
                bus(BusSpec {
                    id: "a",
                    level: None,
                    sends: vec![send("c", 1.0, false, false)],
                    inserts: vec![effect("oxitone.clipper", &[("driveDb", 0.0)])],
                    master_send_ratio: Some(0.0),
                    mute: None,
                    solo: None,
                }),
                bus(BusSpec {
                    id: "b",
                    level: None,
                    sends: vec![send("c", 1.0, false, false)],
                    inserts: vec![],
                    master_send_ratio: Some(0.0),
                    mute: None,
                    solo: None,
                }),
                plain("c"),
            ],
            &registry,
        )
        .unwrap()
    };
    let engine = make();
    assert_eq!(engine.graph_latency_frames(), 72);
    let plan = engine.pdc_plan().clone();
    assert_eq!(
        plan.edge_delays[&("b".to_string(), "c".to_string(), false)],
        72
    );
    assert_eq!(
        plan.edge_delays[&("a".to_string(), "c".to_string(), false)],
        0
    );

    let impulse = |engine: &mut MixerEngine, on_a: bool| {
        let mut out_l = vec![0.0f32; BLOCK];
        let mut out_r = vec![0.0f32; BLOCK];
        let in_l = {
            let mut v = vec![0.0f32; BLOCK];
            v[0] = 1.0;
            v
        };
        let (a_l, a_r, b_l, b_r) = if on_a {
            (
                in_l.clone(),
                in_l.clone(),
                vec![0.0; BLOCK],
                vec![0.0; BLOCK],
            )
        } else {
            (
                vec![0.0; BLOCK],
                vec![0.0; BLOCK],
                in_l.clone(),
                in_l.clone(),
            )
        };
        let inputs = [
            ChannelInput {
                bus_id: "a",
                left: &a_l,
                right: &a_r,
            },
            ChannelInput {
                bus_id: "b",
                left: &b_l,
                right: &b_r,
            },
        ];
        engine.process_block(&inputs, &mut out_l, &mut out_r);
        out_l
            .iter()
            .enumerate()
            .max_by(|x, y| x.1.abs().partial_cmp(&y.1.abs()).unwrap())
            .map(|(i, _)| i)
            .unwrap()
    };
    let mut engine_a = make();
    let peak_a = impulse(&mut engine_a, true);
    let mut engine_b = make();
    let peak_b = impulse(&mut engine_b, false);
    assert_eq!(peak_a, 72, "clipper path impulse lands at 72");
    assert_eq!(peak_a, peak_b, "compensated path lands on the same frame");
}

#[test]
fn topology_order_and_output_are_deterministic() {
    let registry = registry();
    let forward = vec![
        bus(BusSpec {
            id: "z_src",
            level: None,
            sends: vec![send("a_dst", 0.5, false, false)],
            inserts: vec![],
            master_send_ratio: Some(1.0),
            mute: None,
            solo: None,
        }),
        plain("a_dst"),
        plain("m_mid"),
    ];
    let mut shuffled = forward.clone();
    shuffled.reverse();
    let mut engine_f = MixerEngine::build(SR, BLOCK as u32, &forward, &registry).unwrap();
    let mut engine_s = MixerEngine::build(SR, BLOCK as u32, &shuffled, &registry).unwrap();
    assert_eq!(engine_f.bus_order(), engine_s.bus_order());
    let input_for = |_: usize| vec![("z_src", 0.5), ("m_mid", 0.25)];
    let out_f = render(&mut engine_f, 8, &input_for);
    let out_s = render(&mut engine_s, 8, &input_for);
    assert_eq!(out_f.len(), out_s.len());
    for (i, (a, b)) in out_f.iter().zip(out_s.iter()).enumerate() {
        assert_eq!(a.to_bits(), b.to_bits(), "bitwise determinism at {i}");
    }
    engine_f.reset();
    let out_f2 = render(&mut engine_f, 8, &input_for);
    for (i, (a, b)) in out_f.iter().zip(out_f2.iter()).enumerate() {
        assert_eq!(a.to_bits(), b.to_bits(), "reset determinism at {i}");
    }
}
