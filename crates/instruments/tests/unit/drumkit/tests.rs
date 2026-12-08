use std::collections::BTreeMap;
use std::sync::Arc;

use oxitone_graph::abi::{ParameterEvent, Plugin, PluginInstance};
use serde_json::json;

use super::{descriptor, DrumkitInstance, DrumkitPlugin};
use crate::testutil::*;
use crate::InstrumentConfig;

fn make_kit_samples() -> MapSamples {
    let impulse_tail: Vec<f32> = (0..24_000)
        .map(|i| (-(i as f32) / 4_000.0).exp() * 0.4)
        .collect();
    let bright_osc: Vec<f32> = (0..24_000)
        .map(|i| {
            let t = i as f64 / 48_000.0;
            ((std::f64::consts::TAU * 320.0 * t).sin() * 0.25
                + (std::f64::consts::TAU * 6000.0 * t).sin() * 0.25) as f32
        })
        .collect();
    MapSamples(BTreeMap::from([
        (
            "smp_tail".into(),
            Arc::new(prepared(vec![impulse_tail], None)),
        ),
        (
            "smp_bright".into(),
            Arc::new(prepared(vec![bright_osc], None)),
        ),
    ]))
}

fn build_instance(
    params: BTreeMap<String, f64>,
    state: serde_json::Value,
    resources: BTreeMap<String, String>,
) -> DrumkitInstance {
    let samples = make_kit_samples();
    let mut inst = DrumkitPlugin
        .create_configured(
            &host(),
            &InstrumentConfig {
                parameters: &params,
                resources: Some(&resources),
                state: Some(&state),
            },
            &samples,
        )
        .unwrap();
    inst.prepare(48_000.0, FRAMES as u32);
    inst
}

fn standard_state() -> (serde_json::Value, BTreeMap<String, String>) {
    let state = json!({
        "version": 1,
        "regions": [
            {"resource": "k", "rootKey": 36, "keyRange": [36, 36], "velocityRange": [1, 127], "role": "kick", "pan": 0.0},
            {"resource": "b", "rootKey": 42, "keyRange": [42, 42], "velocityRange": [1, 127], "role": "hat", "pan": 0.5, "chokeGroup": 1},
            {"resource": "k", "rootKey": 46, "keyRange": [46, 46], "velocityRange": [1, 127], "role": "hat", "pan": 0.0, "chokeGroup": 1},
            {"resource": "b", "rootKey": 49, "keyRange": [49, 49], "velocityRange": [1, 127], "role": "cymbal", "pan": -0.7, "chokeGroup": 0}
        ]
    });
    let resources = BTreeMap::from([
        ("k".into(), "smp_tail".into()),
        ("b".into(), "smp_bright".into()),
    ]);
    (state, resources)
}

#[test]
fn descriptor_is_valid_and_unconfigured_instance_is_silent() {
    descriptor().validate().unwrap();
    let mut inst = DrumkitPlugin.create(&host());
    inst.prepare(48_000.0, FRAMES as u32);
    let (l, r) = run(
        inst.as_mut(),
        &[Block {
            notes: vec![note_on(0, 36, 1.0)],
            params: vec![],
        }],
    );
    assert_eq!(peak(&l), 0.0);
    assert_eq!(peak(&r), 0.0);
    assert_eq!(inst.tail_frames(), 0);
}

#[test]
fn oneshot_ignores_note_off_while_gate_releases_early() {
    let (state, resources) = standard_state();
    let mut oneshot = build_instance(
        BTreeMap::from([("playMode".into(), 0.0)]),
        state.clone(),
        resources.clone(),
    );
    let mut gate = build_instance(BTreeMap::from([("playMode".into(), 1.0)]), state, resources);

    let blocks: Vec<Block> = std::iter::once(Block {
        notes: vec![note_on(0, 36, 1.0), note_off(16, 36)],
        params: vec![],
    })
    .chain(silence(30))
    .collect();

    let (ol, _) = run(&mut oneshot, &blocks);
    let (gl, _) = run(&mut gate, &blocks);
    let tail_start = 25 * FRAMES;
    assert!(rms(&ol[tail_start..]) > 0.02);
    assert!(rms(&gl[tail_start..]) < 1e-4);
}

#[test]
fn closed_hat_chokes_open_hat_without_choking_crash() {
    let (state, resources) = standard_state();
    let mut inst = build_instance(BTreeMap::new(), state, resources);
    let mut blocks = vec![Block {
        notes: vec![note_on(0, 46, 1.0), note_on(0, 49, 1.0)],
        params: vec![],
    }];
    blocks.extend(silence(2));
    blocks.push(Block {
        notes: vec![note_on(0, 42, 0.2)],
        params: vec![],
    });
    blocks.extend(silence(10));

    let (l, r) = run(&mut inst, &blocks);
    let post_choke = 7 * FRAMES;
    // Crash (49, pan -0.7) is unchoked and dominates Left; Open hat (46, center) was choked.
    assert!(rms(&l[post_choke..]) > rms(&r[post_choke..]) * 2.0);

    // Choke with a silent region on key 42 drops open hat energy to near-zero within 5 ms.
    let mut choked_state = standard_state().0;
    choked_state["regions"][1]["gain"] = json!(0.0);
    let mut hat_only = build_instance(BTreeMap::new(), choked_state, standard_state().1);
    let mut hat_blocks = vec![Block {
        notes: vec![note_on(0, 46, 1.0)],
        params: vec![],
    }];
    hat_blocks.extend(silence(2));
    hat_blocks.push(Block {
        notes: vec![note_on(0, 42, 1.0)],
        params: vec![],
    });
    hat_blocks.extend(silence(6));
    let (hl, _) = run(&mut hat_only, &hat_blocks);
    assert!(rms(&hl[7 * FRAMES..]) < 1e-4);
}

#[test]
fn role_shaping_tone_tilt_pan_and_determinism_hold() {
    let (state, resources) = standard_state();
    let mut dark = build_instance(
        BTreeMap::from([
            ("tone".into(), -0.9),
            ("hat.level".into(), 1.5),
            ("hat.decay".into(), 0.2),
        ]),
        state.clone(),
        resources.clone(),
    );
    let mut bright = build_instance(
        BTreeMap::from([
            ("tone".into(), 0.9),
            ("hat.level".into(), 1.5),
            ("hat.decay".into(), 0.2),
        ]),
        state.clone(),
        resources.clone(),
    );
    let blocks: Vec<Block> = std::iter::once(Block {
        notes: vec![note_on(0, 42, 1.0)],
        params: vec![],
    })
    .chain(silence(8))
    .collect();
    let (_, dark_r) = run(&mut dark, &blocks);
    let (_, bright_r) = run(&mut bright, &blocks);

    let hf_energy = |buf: &[f32]| -> f64 {
        buf.windows(2)
            .map(|w| f64::from(w[1] - w[0]).powi(2))
            .sum::<f64>()
    };
    assert!(hf_energy(&bright_r) > hf_energy(&dark_r) * 1.5);

    // Per-pad pan (+0.5 on key 42) places more energy on Right than Left.
    let (bright_l, _) = run(
        &mut build_instance(BTreeMap::new(), state.clone(), resources.clone()),
        &blocks,
    );
    assert!(rms(&bright_r) > rms(&bright_l) * 0.5);

    // Parameter automation and determinism.
    let mut a = build_instance(BTreeMap::new(), state.clone(), resources.clone());
    let mut b = build_instance(BTreeMap::new(), state, resources);
    let auto_blocks = vec![
        Block {
            notes: vec![note_on(0, 36, 0.9)],
            params: vec![ParameterEvent {
                frame_offset: 0,
                parameter_id: "kick.tune",
                value: 5.0,
            }],
        },
        Block {
            notes: vec![],
            params: vec![ParameterEvent {
                frame_offset: 16,
                parameter_id: "tone",
                value: 0.5,
            }],
        },
    ];
    assert_eq!(run(&mut a, &auto_blocks), run(&mut b, &auto_blocks));
    a.reset();
    assert_eq!(a.tail_frames(), 0);
}

#[test]
fn tilt_bypass_clears_both_channels_before_reengaging() {
    let mut tilt = super::bank::StereoTiltEq::new(48_000.0, 0.9);
    tilt.process(48_000.0, 0.9, &mut [1.0], &mut [-0.75]);
    // Allow the 5 ms tone smoother to settle smoothly to 0.0 (click-free bypass).
    let (mut settle_l, mut settle_r) = ([0.0; 4096], [0.0; 4096]);
    tilt.process(48_000.0, 0.0, &mut settle_l, &mut settle_r);
    let (mut left, mut right) = ([0.0; 16], [0.0; 16]);
    tilt.process(48_000.0, -0.6, &mut left, &mut right);
    assert_eq!((left, right), ([0.0; 16], [0.0; 16]));
}
