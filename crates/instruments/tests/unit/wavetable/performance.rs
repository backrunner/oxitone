use super::{
    layer_tests::{amplitude, synth},
    tuning_tests::notes,
};
use crate::testutil::*;
use oxitone_graph::{
    midi::{MidiEvent, MidiMessage},
    ProcessContext,
};
use serde_json::json;

const PURE: &[(&str, f64)] = &[
    ("oscA.wavetable", 0.),
    ("filter.cutoff", 20000.),
    ("amp.attack", 0.),
    ("amp.sustain", 1.),
    ("amp.release", 0.),
];

#[test]
fn unfiltered_signal_ignores_cutoff_and_resonance_and_wide_unison_resets() {
    let render = |hz, q, mode, wide, spread| {
        let mut inst = synth(
            &[
                ("oscA.unison", 7.),
                ("oscA.detune", 20.),
                ("oscA.spread", spread),
                ("oscA.phaseSpread", 1.),
                ("filter.type", mode),
                ("filter.cutoff", hz),
                ("filter.resonance", q),
            ],
            json!({"version":1,"oversampling":1,"performance":{"wideUnison":wide}}),
        );
        let audio = run(&mut inst, &notes());
        inst.reset();
        assert_eq!(audio, run(&mut inst, &notes()));
        audio
    };
    let wide = render(20., 1., 3., true, 1.);
    assert_eq!(wide, render(20000., 0., 3., true, 1.));
    assert_ne!(wide, render(20000., 0., 0., true, 1.));
    assert_ne!(wide, render(20., 1., 3., false, 1.));
    assert_ne!(wide.0, wide.1);
    let mono = render(20., 1., 3., true, 0.);
    assert_eq!(mono.0, mono.1);
}

fn pcm() -> Vec<f64> {
    (0..8192)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / 128.;
            0.6 * a.sin() + 0.28 * (2. * a).sin()
        })
        .collect()
}

#[test]
fn detected_pitch_grains_and_spectral_peaks_transpose_to_key() {
    for mode in ["extract", "granular", "spectral"] {
        let mut source = json!({"mode":mode,"sampleRate":48000,"pcm":pcm()});
        if mode != "extract" {
            source["rootHz"] = json!(375.);
        }
        let mut inst = synth(
            PURE,
            json!({"version":1,"oversampling":1,"layers":{"oscA":{"source":source}}}),
        );
        let (l, r) = run(&mut inst, &notes());
        assert_eq!(l, r);
        assert!(l.iter().all(|x| x.is_finite()));
        let first = amplitude(&l[24000..], 440.);
        let second = amplitude(&l[24000..], 880.);
        eprintln!("{mode} {first} {second}");
        assert!(first > 0.30 && second > 0.12);
        inst.reset();
        assert_eq!(run(&mut inst, &notes()).0, l);
    }
}

#[test]
fn harmonic_stretch_and_two_phase_stages_are_independent() {
    let input = json!({"version":1,"oversampling":1,"oscA":[pcm()[..128].to_vec()],
          "layers":{"oscA":{"spectralWarp":{"stretch":2.}}}});
    let mut inst = synth(PURE, input.clone());
    let l = run(&mut inst, &notes()).0;
    assert!(amplitude(&l[24000..], 1320.) > 0.08);
    assert!(amplitude(&l[24000..], 880.) < 0.0001);
    let mut params = PURE.to_vec();
    params.extend([("oscA.warpMode", 3.), ("oscA.warp", 0.15)]);
    let single = run(&mut synth(&params, input.clone()), &notes()).0;
    assert_ne!(l, single);
    let mut double = input;
    double["layers"]["oscA"]["warp2"] = json!({"mode":"bend","amount":0.8});
    let dual = run(&mut synth(&params, double), &notes()).0;
    assert_ne!(dual, single);
    assert!(dual.iter().all(|x| x.is_finite()));
}

#[test]
fn arp_step_gates_rests_and_retrigger_are_frame_accurate() {
    let render = |block| {
        let mut inst = synth(
            PURE,
            json!({"version":1,"oversampling":1,"performance":{"arp":{
              "order":"up","stepBeats":0.25,"steps":[{"semitones":0,"gate":0.5,"velocity":1.},
              {"semitones":12,"gate":1.,"velocity":1.},{"semitones":0,"gate":1.,"velocity":0.}]
            }}}),
        );
        let mut out = vec![0.; 24000];
        let keys = [note_on(17, 69, 1.), note_on(17, 57, 1.)];
        for (i, left) in out.chunks_mut(block).enumerate() {
            let mut right = [0.; 128];
            inst.process(&mut ProcessContext {
                frames: left.len(),
                sample_rate: 48000.,
                inputs: &[],
                outputs: &mut [left, &mut right],
                note_events: if i == 0 { &keys } else { &[] },
                parameter_events: &[],
                transport: None,
                sidechain: None,
            });
        }
        out
    };
    let l = render(128);
    assert_eq!(l, render(53));
    assert!(l[..17].iter().all(|v| *v == 0.));
    assert!(amplitude(&l[100..2800], 220.) > 0.3);
    assert!(rms(&l[3020..6017]) < 1e-7);
    assert!(amplitude(&l[6500..11800], 880.) > 0.3);
    assert!(rms(&l[12020..18017]) < 1e-7);
    assert!(rms(&l[18020..20000]) > 0.1);
}

fn event(frame_offset: u32, data: [u8; 3]) -> MidiEvent {
    MidiEvent {
        frame_offset,
        message: MidiMessage::Channel(data),
    }
}
#[test]
fn mpe_same_key_independent_bend_pressure_slide_and_release() {
    let mut values = PURE.to_vec();
    values.extend([
        ("mod.0.source", 15.),
        ("mod.0.target", 9.),
        ("mod.0.amount", 1.),
        ("mod.1.source", 16.),
        ("mod.1.target", 9.),
        ("mod.1.amount", -1.),
    ]);
    let mut inst = synth(
        &values,
        json!({"version":1,"oversampling":1,"performance":{"bendRange":12.}}),
    );
    inst.stage_midi(
        &[
            event(37, [0x92, 69, 127]),
            event(37, [0xe2, 127, 127]),
            event(37, [0xb2, 74, 127]),
        ],
        &[],
    )
    .unwrap();
    inst.stage_midi(
        &[event(17, [0x91, 69, 127]), event(17, [0xd1, 127, 0])],
        &[],
    )
    .unwrap();
    let (l, r) = run(&mut inst, &silence(100));
    assert!(l[..37].iter().all(|v| *v == 0.));
    assert!(amplitude(&l[512..], 880.) > 0.3 && amplitude(&r[512..], 440.) > 0.3);
    assert!(amplitude(&l[512..], 440.) < 0.01 && amplitude(&r[512..], 880.) < 0.01);
    inst.stage_midi(&[event(5, [0x82, 69, 0])], &[]).unwrap();
    let (l, r) = run(&mut inst, &silence(8));
    assert!(rms(&l[20..]) < 1e-7 && rms(&r) > 0.2);
    inst.stage_midi(&[event(3, [0xa1, 69, 0])], &[]).unwrap();
    let (l, r) = run(&mut inst, &silence(8));
    assert_eq!(l[4..], r[4..]);
    inst.reset();
    assert_eq!(rms(&run(&mut inst, &silence(8)).0), 0.);
}

#[test]
fn stereo_remap_and_bus_sends_are_independent() {
    let patch = json!({"version":1,"oversampling":1,"performance":{"keyRatio":0.5,
        "stereo":{"left":[0.,1.],"right":[1.,0.]},
        "buses":[{"sends":[1,0,0,0],"pan":-1.},{"sends":[0,0,0,1]}]}});
    let (l, r) = run(&mut synth(PURE, patch), &notes());
    assert!(amplitude(&l[24000..], 220.) > 0.06);
    assert_eq!(rms(&r), 0.);
}

#[test]
fn pre_filter_bus_preserves_cancellation_and_independent_channels() {
    let bus: super::performance::Bus = serde_json::from_value(json!({
        "sends": [1., 1., 1., 1.]
    }))
    .unwrap();
    let quiet = 2.0f32.powi(-26);
    assert_eq!(
        bus.process([[1., 0.], [quiet, 0.], [-1., 0.], [0., 0.]]),
        [quiet, 0.]
    );
    let independent = [1., 2.0f32.powi(-80)];
    assert_eq!(
        bus.process([independent, [0.; 2], [0.; 2], [0.; 2]]),
        independent
    );
}

#[test]
fn pre_filter_bus_applies_configured_send_and_width_before_pcm_rounding() {
    let small = 2.0f64.powi(-26);
    let bus: super::performance::Bus = serde_json::from_value(json!({
        "sends": [1., 1. - small, 0., 0.], "width": 1. + small
    }))
    .unwrap();
    let out = bus.process([[1., 0.], [-1., 0.], [0.; 2], [0.; 2]]);
    assert_eq!(out, [small as f32, (-small * small * 0.5) as f32]);
}
