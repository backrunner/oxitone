//! Bounded echoes, decay envelopes and phase trajectories derived from source settings.
use crate::plugin::plot::dispatch::{Input, Plot};
use std::f64::consts::TAU;

/// Explicit seconds take precedence in the engine. Do not offer an ineffective beats control.
pub fn active_parameter(details: &crate::plugin::details::PluginDetails, id: &str) -> bool {
    let (beats_id, seconds_id) = match details.info.descriptor.plugin_id.as_str() {
        "oxitone.delay" => ("timeBeats", "timeSeconds"),
        "oxitone.auto-pan" | "oxitone.compressor" | "oxitone.limiter" => {
            ("rateBeats", "rateSeconds")
        }
        _ => return true,
    };
    if id != beats_id && id != seconds_id {
        return true;
    }
    let seconds = details
        .parameters
        .iter()
        .any(|v| !v.host && v.spec.id == seconds_id && v.explicit);
    id == if seconds { seconds_id } else { beats_id }
}

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    match p.id() {
        "oxitone.delay" => vec![super::space::echoes(p)],
        "oxitone.reverb" => super::space::reverb(p),
        "oxitone.auto-pan" => vec![auto_pan(p)],
        _ => vec![motion(p)],
    }
}
fn auto_pan(p: &Input<'_>) -> Plot {
    let seconds = active_parameter(p.details, "rateSeconds");
    let period = p.v(if seconds { "rateSeconds" } else { "rateBeats" });
    let unit = if seconds { "s" } else { "beats" };
    let stereo = p.v("stereoPhase");
    let depth = p.v("depth");
    let shape = p.v("shape").round() as u8;
    let mut plot = Plot::new(
        "Auto-pan LFO",
        format!(
            "{period:.2} {unit} cycle · bass bypass {:.0} Hz",
            p.v("bassBypassHz")
        ),
    );
    plot.x = (0..=4)
        .map(|i| {
            (
                i as f32 / 4.,
                format!("{:.2} {unit}", period * i as f64 / 4.),
            )
        })
        .collect();
    plot.y = vec![(0., "1.0".into()), (0.5, "0.5".into()), (1., "0.0".into())];
    for ch in 0..2 {
        plot.curve(["L", "R"][ch], ch, |x| {
            let phase = (x + ch as f64 * stereo).fract();
            let wave = match shape {
                1 => 1. - (2. * phase - 1.).abs(),
                2 => 1. - phase,
                3 => {
                    if phase < 0.5 {
                        1.
                    } else {
                        0.
                    }
                }
                _ => 0.5 + 0.5 * (TAU * phase).sin(),
            };
            let gain = 1. - depth * (1. - wave);
            1. - gain
        });
    }
    plot
}
fn motion(p: &Input<'_>) -> Plot {
    let phaser = p.id() == "oxitone.phaser";
    let rate = p.v("rateHz");
    let duration = 1. / rate;
    let ensemble = p.id() == "oxitone.chorus" && p.v("voices") >= 0.5;
    let (base, depth, stereo, max) = match p.id() {
        "oxitone.chorus" => (
            p.v("delayMs"),
            p.v("depth") * 8.,
            0.25,
            if ensemble { 56. } else { 46. },
        ),
        "oxitone.flanger" => (
            p.v("delayMs"),
            p.v("depthMs") * 0.5,
            p.v("stereo") * 0.5,
            20.,
        ),
        _ => (
            p.v("centerHz"),
            p.v("depth") * 2.,
            0.25,
            32000_f64.min(p.sample_rate * 0.9),
        ),
    };
    let mut plot = Plot::new(
        if phaser {
            "Allpass sweep"
        } else {
            "Stereo delay sweep"
        },
        format!("{rate:.2} Hz · one modulation cycle"),
    );
    plot.x = (0..=4)
        .map(|i| (i as f32 / 4., format!("{:.2} s", duration * i as f64 / 4.)))
        .collect();
    plot.y = if phaser {
        vec![
            (0., format!("{:.1}k Hz", max / 1000.)),
            (0.5, format!("{:.0}", (20. * max).sqrt())),
            (1., "20".into()),
        ]
    } else {
        vec![
            (0., format!("{max:.0} ms")),
            (0.5, format!("{:.0}", max / 2.)),
            (1., "0".into()),
        ]
    };
    for ch in 0..2 {
        let label = if ensemble {
            ["L1", "R1"][ch]
        } else {
            ["L", "R"][ch]
        };
        plot.curve(label, ch, |x| {
            let wave = (TAU * (x + ch as f64 * stereo)).sin();
            if phaser {
                1. - ((base * 2f64.powf(depth * wave) / 20.).ln() / (max / 20.).ln())
            } else {
                1. - (base + depth * (1. + wave)) / max
            }
        });
        if ensemble {
            plot.curve(["L2", "R2"][ch], ch + 2, |x| {
                let wave = (TAU * (x + ch as f64 * stereo)).sin();
                1. - (base * 1.37 + depth * 0.82 * (1. - wave)) / max
            });
        }
    }
    plot
}
