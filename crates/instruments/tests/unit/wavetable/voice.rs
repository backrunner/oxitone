//! WavetableSynth voice allocation, polyphony cap, mono, and legato glide tests.

use std::collections::BTreeMap;

use oxitone_graph::abi::PluginInstance;

use super::{WavetableSynthInstance, WavetableSynthPlugin};
use crate::testutil::*;
use crate::InstrumentConfig;

fn configured(params: &BTreeMap<String, f64>) -> WavetableSynthInstance {
    let config = InstrumentConfig::new(params);
    let mut instance = WavetableSynthPlugin
        .create_configured(&host(), &config)
        .expect("valid config");
    instance.prepare(48_000.0, 128);
    instance
}

#[test]
fn polyphony_is_capped_at_64_and_steals() {
    let mut params = BTreeMap::new();
    params.insert("amp.release".to_string(), 8.0);
    let mut instance = configured(&params);
    let notes: Vec<_> = (0..70u8).map(|i| note_on(0, 20 + i, 0.5)).collect();
    let (l, _) = run(
        &mut instance,
        &[Block {
            notes,
            params: vec![],
        }],
    );
    assert_eq!(instance.active_voice_count(), 64);
    assert!(peak(&l) > 0.0, "stolen-in note still sounds");
}

#[test]
fn mono_and_legato_keep_a_single_voice() {
    for (mode, name) in [(1.0, "mono"), (2.0, "legato")] {
        let mut params = BTreeMap::new();
        params.insert("voiceMode".to_string(), mode);
        params.insert("glide".to_string(), 0.1);
        let mut instance = configured(&params);
        let (l, _) = run(
            &mut instance,
            &[Block {
                notes: vec![note_on(0, 60, 0.8), note_on(64, 67, 0.8)],
                params: vec![],
            }],
        );
        assert_eq!(instance.active_voice_count(), 1, "{name} keeps one voice");
        assert!(peak(&l) > 0.0, "{name} voice sounds");
    }
}

#[test]
fn legato_glide_bends_pitch_continuously() {
    // With glide, the transition between two notes must not restart the
    // waveform: the instantaneous frequency during the glide lies between
    // the two note frequencies (130.8 Hz → 261.6 Hz).
    let mut params = BTreeMap::new();
    params.insert("voiceMode".to_string(), 2.0);
    params.insert("glide".to_string(), 0.05);
    params.insert("oscA.wavetable".to_string(), 0.0); // sine
    let mut instance = configured(&params);
    let blocks: Vec<Block> = std::iter::once(Block {
        notes: vec![note_on(0, 48, 1.0)],
        params: vec![],
    })
    .chain(silence(10))
    .chain(std::iter::once(Block {
        notes: vec![note_on(0, 60, 1.0)],
        params: vec![],
    }))
    .chain(silence(20))
    .collect();
    let (l, _) = run(&mut instance, &blocks);
    let glide_region = &l[11 * FRAMES..13 * FRAMES];
    let crossings = glide_region
        .windows(2)
        .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
        .count();
    let seconds = glide_region.len() as f64 / 48_000.0;
    let freq = crossings as f64 / seconds;
    assert!(
        (140.0..=270.0).contains(&freq),
        "glide frequency {freq} Hz must stay between the note frequencies"
    );
}

#[test]
fn sixteen_unison_voices_render_on_both_oscillators() {
    // The per-voice Nyquist mask needs one bit for each of the 16 unison slots.
    let mut params = BTreeMap::new();
    for osc in ["oscA", "oscB"] {
        params.insert(format!("{osc}.unison"), 16.0);
        params.insert(format!("{osc}.detune"), 40.0);
    }
    params.insert("osc.mix".to_string(), 0.5);
    let mut instance = configured(&params);
    let (l, r) = run(
        &mut instance,
        &[Block {
            notes: vec![note_on(0, 57, 0.8)],
            params: vec![],
        }],
    );
    assert!(l.iter().chain(&r).all(|s| s.is_finite()));
    assert!(peak(&l) > 0.0 && peak(&r) > 0.0, "all sixteen voices sound");
}
