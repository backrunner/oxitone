//! Frequency diagrams use the same EQ coefficients and filter parameter semantics as DSP.
pub(super) mod math;

use crate::{
    plugin::controls::parameter_drag::Range,
    plugin::plot::dispatch::{Input, Plot, Trace},
    plugin::plot::graph::handle::{Axis, Handle},
    plugin::plot::response_view::response_db,
};
pub use math::filter_db;
use oxitone_dsp::biquad::{design, BiquadKind};

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    if p.id() == "oxitone.resonator" {
        return vec![modes(p)];
    }
    let title = match p.id() {
        "oxitone.eq" => "Equalizer",
        "oxitone.convolver" => "IR bandwidth",
        "oxitone.de-esser" => "Sibilance suppression",
        _ => "Filter response",
    };
    let detail = match p.id() {
        "oxitone.nonlinear-filter" => "Small-signal response · drive changes saturation",
        "oxitone.convolver" => "Wet filter response · impulse shapes the room",
        "oxitone.de-esser" => "Max suppression band · handle sets freq & threshold",
        _ => "Frequency / gain",
    };
    let mut plot = Plot::new(title, detail);
    p.frequency_axis(&mut plot);
    plot.baseline = 1. / 3.;
    plot.y = [
        (0., "+24"),
        (1. / 3., "0 dB"),
        (2. / 3., "−24"),
        (1., "−48"),
    ]
    .map(|(v, s)| (v, s.into()))
    .to_vec();
    if p.id() == "oxitone.eq" {
        plot.diagram = crate::plugin::plot::dispatch::Diagram::Equalizer;
        plot.baseline = 0.5;
        let y = |db: f64| (24. - db) / 48.;
        plot.y = [
            (0., "+24"),
            (0.25, "+12"),
            (0.5, "0 dB"),
            (0.75, "−12"),
            (1., "−24"),
        ]
        .map(|(v, s)| (v, s.into()))
        .to_vec();
        let kinds = [
            BiquadKind::LowShelf,
            BiquadKind::Peak,
            BiquadKind::Peak,
            BiquadKind::HighShelf,
        ];
        let bands: Vec<_> = kinds
            .into_iter()
            .enumerate()
            .map(|(i, kind)| {
                let band = i + 1;
                let q = if band == 2 || band == 3 {
                    p.v(&format!("band{band}.q"))
                } else {
                    1.
                };
                design(
                    kind,
                    p.sample_rate,
                    p.v(&format!("band{band}.freqHz")),
                    q,
                    p.v(&format!("band{band}.gainDb")),
                )
            })
            .collect();
        for (i, coefficients) in bands.iter().enumerate() {
            plot.curve(&format!("Band {}", i + 1), i + 1, |x| {
                y(response_db(*coefficients, p.hz(x), p.sample_rate))
            });
            let hz = p.v(&format!("band{}.freqHz", i + 1));
            let x = ((hz / 20.).ln() / (p.hz_max() / 20.).ln()).clamp(0., 1.) as f32;
            plot.handles.push(Handle {
                label: (i + 1).to_string(),
                position: (
                    x,
                    y(p.v(&format!("band{}.gainDb", i + 1))).clamp(0., 1.) as f32,
                ),
                color: i + 1,
                auxiliary: if i == 1 || i == 2 {
                    p.details
                        .parameters
                        .iter()
                        .find(|v| v.spec.id == format!("band{}.q", i + 1))
                        .map(|v| Axis::new(v.spec.id.clone(), Range::parameter(&v.spec)))
                } else {
                    None
                },
                x: Some(Axis::new(
                    format!("band{}.freqHz", i + 1),
                    Range::frequency(p.hz_max()),
                )),
                y: Some(Axis::new(
                    format!("band{}.gainDb", i + 1),
                    Range::linear(-24., 24.),
                )),
            });
        }
        plot.curve("Sum", 0, |x| {
            y(bands
                .iter()
                .map(|c| response_db(*c, p.hz(x), p.sample_rate))
                .sum())
        });
    } else if p.id() == "oxitone.de-esser" {
        plot.curve("Reduction", 0, |x| y(filter_db(p, p.hz(x))));
        plot.curve("Threshold", 2, |_| y(p.v("thresholdDb")));
        let q = p
            .details
            .parameters
            .iter()
            .find(|v| v.spec.id == "q")
            .unwrap();
        plot.handles.push(Handle {
            label: "S".into(),
            position: (
                Range::frequency(p.hz_max())
                    .fraction(p.v("frequencyHz"))
                    .clamp(0., 1.) as f32,
                y(p.v("thresholdDb")).clamp(0., 1.) as f32,
            ),
            color: 0,
            x: Some(Axis::new("frequencyHz", Range::frequency(p.hz_max()))),
            y: Some(Axis::new("thresholdDb", Range::linear(-48., 24.))),
            auxiliary: Some(Axis::new("q", Range::parameter(&q.spec))),
        });
    } else {
        let mode = (p.v("mode") as usize).min(4);
        let allpass = p.id() == "oxitone.filter" && mode == 4;
        if allpass {
            plot.detail = "Frequency / phase".into();
            plot.baseline = 0.;
            let stages = if p.v("slope") >= 0.5 { 2. } else { 1. };
            plot.y = vec![
                (0., "0°".into()),
                (0.5, if stages > 1. { "−360°" } else { "−180°" }.into()),
                (1., if stages > 1. { "−720°" } else { "−360°" }.into()),
            ];
            plot.curve("Phase", 0, |x| math::allpass_phase(p, p.hz(x)));
        } else {
            plot.curve("Wet", 0, |x| y(filter_db(p, p.hz(x))));
        }
        if matches!(p.id(), "oxitone.filter" | "oxitone.nonlinear-filter") {
            let resonance = p
                .details
                .parameters
                .iter()
                .find(|v| v.spec.id == "resonance")
                .unwrap();
            let hy = if mode == 3 || allpass {
                1. - Range::parameter(&resonance.spec).fraction(p.v("resonance"))
            } else {
                y(filter_db(p, p.v("cutoffHz")))
            };
            plot.handles.push(Handle {
                label: "F".into(),
                position: (
                    Range::frequency(p.hz_max())
                        .fraction(p.v("cutoffHz"))
                        .clamp(0., 1.) as f32,
                    hy.clamp(0., 1.) as f32,
                ),
                color: 0,
                auxiliary: None,
                x: Some(Axis::new("cutoffHz", Range::frequency(p.hz_max()))),
                y: Some(Axis::new("resonance", Range::parameter(&resonance.spec))),
            });
        }
    }
    vec![plot]
}
fn y(db: f64) -> f64 {
    (24. - db) / 72.
}

fn modes(p: &Input<'_>) -> Plot {
    let decay = p.v("decaySeconds");
    let mut plot = Plot::new(
        "Resonant modes",
        format!("Four tuned modes · {decay:.2} s fundamental decay"),
    );
    p.frequency_axis(&mut plot);
    plot.y = vec![(0., format!("{decay:.2} s")), (1., "0".into())];
    for ch in 0..2 {
        for m in 0..4 {
            let hz = p.v("frequencyHz")
                * (m + 1) as f64
                * (1. + p.v("inharmonicity") * m as f64 * 0.173)
                * 2f64.powf((ch as f64 * 2. - 1.) * p.v("spread") * m as f64 / 1200.);
            if hz >= p.sample_rate * 0.48 {
                continue;
            }
            let x = ((hz / 20.).ln() / (p.hz_max() / 20.).ln()) as f32;
            let height = 1. / (1. + m as f64 * (1. - p.v("brightness")));
            plot.traces.push(Trace {
                label: if m == 0 {
                    ["L", "R"][ch].into()
                } else {
                    String::new()
                },
                color: ch,
                points: vec![(x, 1.), (x, 1. - height as f32)],
            });
        }
    }
    plot
}
