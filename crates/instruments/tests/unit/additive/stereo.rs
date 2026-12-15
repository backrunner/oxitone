use std::collections::BTreeMap;

use oxitone_graph::abi::ParameterEvent;

use super::*;
use crate::testutil::*;

#[test]
fn spread_automation_from_mono_after_harmonic_decay_has_no_right_channel_step() {
    let map = BTreeMap::from([
        ("partials".into(), 32.0),
        ("rolloff".into(), 0.2),
        ("harmonicDecay".into(), 1.0),
        ("amp.attack".into(), 0.005),
        ("amp.sustain".into(), 1.0),
        ("spread".into(), 0.0),
    ]);
    let mut inst = create_v3(&AdditiveSynthPlugin, &host(), &map, None, None, None).unwrap();
    let mut blocks = silence(90);
    blocks[0].notes.push(note_on(0, 60, 0.9));
    blocks[80].params.push(ParameterEvent {
        frame_offset: 0,
        parameter_id: "spread",
        value: 1.0,
    });

    let (l, r) = run(&mut inst, &blocks);
    let boundary = 80 * FRAMES;
    let max_step_l = l[boundary - 4..boundary + 32]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    let max_step_r = r[boundary - 4..boundary + 32]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(
        max_step_r <= max_step_l * 1.25 + 1e-3,
        "right channel jumped on mono->stereo spread transition: step_l={max_step_l}, step_r={max_step_r}"
    );
}
