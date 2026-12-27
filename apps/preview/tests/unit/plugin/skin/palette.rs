//! Every bundled identity stays readable on its own faceplate and display, in both appearances.
use super::{faceplate, plate, screen};
use crate::{
    plugin::skin::identity::identity,
    ui::theme::{contrast, mix, Theme},
};
use gpui::WindowAppearance;

pub(crate) const DEVICES: [&str; 52] = [
    "wavetable",
    "additive",
    "noise",
    "sampler",
    "multisampler",
    "drumkit",
    "slicer",
    "eq",
    "dynamic-eq",
    "filter",
    "nonlinear-filter",
    "isolator",
    "bass-contour",
    "spectral-balancer",
    "compressor",
    "bus-compressor",
    "gate",
    "limiter",
    "maximizer",
    "compactor",
    "multiband",
    "multiband-dynamics",
    "multiband-transient",
    "de-esser",
    "transient-shaper",
    "distortion",
    "clipper",
    "saturator",
    "bitcrush",
    "exciter",
    "warmth",
    "bass-enhancer",
    "tape",
    "delay",
    "reverb",
    "convolver",
    "resonator",
    "chorus",
    "flanger",
    "phaser",
    "pitch-shifter",
    "frequency-shifter",
    "auto-pan",
    "balance",
    "spreader",
    "stereo-imager",
    "utility",
    "spectrum",
    "oscilloscope",
    "vectorscope",
    "spectrogram",
    "loudness",
];

fn readable(device: &str, role: &str, color: u32, surface: u32, minimum: f32) {
    let ratio = contrast(color, surface);
    assert!(
        ratio >= minimum,
        "{device} {role}: {color:06x} on {surface:06x} is {ratio:.2}, below {minimum}"
    );
}

#[test]
fn faceplate_text_and_accents_stay_readable() {
    for appearance in [WindowAppearance::Dark, WindowAppearance::Light] {
        let host = Theme::from_appearance(appearance);
        for id in DEVICES {
            let skin = identity(&format!("oxitone.{id}")).expect(id);
            let t = faceplate(host, skin);
            let top = mix(
                plate(skin, t.dark),
                0xffffff,
                if t.dark { 0.055 } else { 0.45 },
            );
            let foot = mix(
                plate(skin, t.dark),
                0x000000,
                if t.dark { 0.30 } else { 0.05 },
            );
            for surface in [top, t.panel, foot, t.inset, t.raised] {
                readable(id, "text", t.text, surface, 7.);
                readable(id, "muted", t.muted, surface, 4.5);
                readable(id, "accent", t.accent, surface, 3.);
            }
            readable(id, "accent label", t.accent, t.panel, 4.5);
            readable(id, "on accent", t.on_accent, t.accent, 4.5);
        }
    }
}

#[test]
fn display_traces_and_labels_stay_readable() {
    for id in DEVICES {
        let skin = identity(&format!("oxitone.{id}")).expect(id);
        let t = screen(skin);
        readable(id, "trace", t.accent, t.scope, 4.5);
        readable(id, "second trace", t.secondary, t.scope, 4.5);
        readable(id, "scale", t.muted, t.scope, 4.5);
    }
}

#[test]
fn devices_have_their_own_colors() {
    let mut seen = std::collections::HashMap::new();
    for id in DEVICES {
        let skin = identity(&format!("oxitone.{id}")).unwrap();
        assert_ne!(skin.accent, skin.second, "{id}");
        assert!(!skin.tagline.is_empty());
        if let Some(other) = seen.insert((skin.accent, skin.second), id) {
            panic!("{id} and {other} share a color pair");
        }
    }
    assert!(identity("example.drums").is_none());
}
