//! Rendered voices measured against closed-form signals.
use super::{layer_tests::synth, tuning_tests::notes};
use crate::testutil::*;
use serde_json::json;
use std::f64::consts::TAU;

const RATE: f64 = 48_000.;

/// A settled sine voice (440 Hz) without its filter, plus `given` settings.
fn sine(given: &[(&str, f64)]) -> Vec<f32> {
    let mut params = vec![
        ("oscA.wavetable", 0.),
        ("filter.type", 3.),
        ("amp.attack", 0.),
        ("amp.sustain", 1.),
    ];
    params.extend_from_slice(given);
    let mut voice = synth(&params, json!({"version":1,"oversampling":1}));
    run(&mut voice, &notes()).0[8192..40960].to_vec()
}

#[test]
fn moving_pitch_and_cutoff_leave_no_control_rate_sidebands() {
    // Held for 32 samples at a time, these controls used to reach -69 and -55 dB.
    let siren = sine(&[("lfo.rateHz", 8.), ("lfo.pitch", 12.)]);
    let wobble = sine(&[
        ("lfo.rateHz", 6.),
        ("lfo.cutoff", 36.),
        ("filter.type", 0.),
        ("filter.cutoff", 600.),
        ("filter.resonance", 0.5),
    ]);
    for (name, pcm, hz, limit) in [
        ("siren", siren, 3000., -100.),
        ("wobble", wobble, 1900., -70.),
    ] {
        let level = energy_above_db(&pcm, hz, RATE);
        println!("{name}: {level:.1} dB above {hz} Hz");
        assert!(level < limit, "{name}: {level:.1} dB");
    }
}

#[test]
fn a_modulation_envelope_bends_the_pitch_from_the_first_sample() {
    // A linear decay from +24 semitones over 50 ms: the phase is known in closed form.
    let mut voice = synth(
        &[
            ("oscA.wavetable", 0.),
            ("filter.type", 3.),
            ("amp.attack", 0.),
            ("amp.sustain", 1.),
            ("modEnv.attack", 0.),
            ("modEnv.decay", 0.05),
            ("modEnv.sustain", 0.),
            ("mod.1.source", 5.),
            ("mod.1.target", 0.),
            ("mod.1.amount", 1.),
        ],
        json!({"version":1,"oversampling":1}),
    );
    let pcm = &run(&mut voice, &notes()).0[17..17 + 2400];
    let mut phase = 0f64;
    let exact: Vec<f64> = (0..pcm.len())
        .map(|i| {
            let value = (TAU * phase).sin();
            phase += 440. * 4f64.powf(1. - i as f64 / 2400.) / RATE;
            value
        })
        .collect();
    let product: f64 = pcm.iter().zip(&exact).map(|(&x, y)| f64::from(x) * y).sum();
    let gain = product / exact.iter().map(|y| y * y).sum::<f64>();
    let error: f64 = pcm
        .iter()
        .zip(&exact)
        .map(|(&x, y)| (f64::from(x) - gain * y).powi(2))
        .sum();
    let level = 10. * (error / (gain * product)).log10();
    println!("pitch envelope: {level:.1} dB from the exact phase");
    assert!(level < -40., "{level:.1} dB");
}
