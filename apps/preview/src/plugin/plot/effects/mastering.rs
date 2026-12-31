//! Source-derived plots for stereo imager, dynamic EQ & spectral balancer.
use crate::{
    plugin::controls::parameter_drag::Range,
    plugin::plot::dispatch::{Input, Plot, Region, Trace},
    plugin::plot::graph::handle::{Axis, Handle},
    plugin::plot::response_view::response_db,
};
use oxitone_dsp::biquad::{design, BiquadKind};
use std::f64::consts::TAU;

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    match p.id() {
        "oxitone.stereo-imager" => vec![imager_bands(p), imager_field(p)],
        "oxitone.dynamic-eq" => vec![dynamic_eq(p), dynamic_timing(p)],
        _ => vec![spectral_target(p)],
    }
}

fn hz_x(p: &Input<'_>, hz: f64) -> f32 {
    Range::frequency(p.hz_max()).fraction(hz).clamp(0., 1.) as f32
}

fn imager_bands(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new(
        "Band width",
        format!(
            "3-band M/S width · stereoize {:.0}% ({:.1} ms)",
            p.v("stereoize") * 100.,
            p.v("stereoizeMs")
        ),
    );
    p.frequency_axis(&mut plot);
    plot.baseline = 0.5;
    plot.y = vec![(0., "200%".into()), (0.5, "100%".into()), (1., "0%".into())];
    let low_e = hz_x(p, p.v("lowHz"));
    let high_e = hz_x(p, p.v("highHz")).max(low_e);
    let edges = [0., low_e, high_e, 1.];
    for (i, id) in ["lowHz", "highHz"].into_iter().enumerate() {
        plot.handles.push(Handle {
            label: ["L", "H"][i].into(),
            position: (edges[i + 1], 0.2),
            color: i,
            x: Some(Axis::new(id, Range::frequency(p.hz_max()))),
            y: None,
            auxiliary: None,
        });
    }
    let widths = ["lowWidth", "midWidth", "highWidth"];
    for (i, name) in ["Low", "Mid", "High"].into_iter().enumerate() {
        plot.regions.push(Region {
            label: name.into(),
            color: i,
            rect: [edges[i], 0., edges[i + 1] - edges[i], 1.],
        });
        let y = (1. - p.v(widths[i]) / 2.).clamp(0., 1.) as f32;
        plot.traces.push(Trace {
            label: name.into(),
            color: i,
            points: vec![(edges[i], y), (edges[i + 1], y)],
        });
        plot.handles.push(Handle {
            label: (i + 1).to_string(),
            position: (((edges[i] + edges[i + 1]) * 0.5).clamp(0., 1.), y),
            color: i,
            x: None,
            y: Some(Axis::new(widths[i], Range::linear(0., 2.))),
            auxiliary: None,
        });
    }
    plot
}

fn imager_field(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new("Stereo projection", "M/S circle per band");
    plot.diagram = crate::plugin::plot::dispatch::Diagram::Stereo;
    plot.x = vec![
        (0., "−Side".into()),
        (0.5, "0".into()),
        (1., "+Side".into()),
    ];
    plot.y = vec![(0., "+Mid".into()), (0.5, "0".into()), (1., "−Mid".into())];
    let st = p.v("stereoize") * 0.45;
    for (label, w, c) in [
        ("Low", p.v("lowWidth"), 0),
        ("Mid", (p.v("midWidth").powi(2) + st * st).sqrt(), 1),
        ("High", (p.v("highWidth").powi(2) + st * st).sqrt(), 2),
    ] {
        plot.traces.push(Trace {
            label: label.into(),
            color: c,
            points: (0..=128)
                .map(|i| {
                    let a = i as f64 / 128. * TAU;
                    (
                        (0.5 + 0.2 * a.sin() * w).clamp(0., 1.) as f32,
                        (0.5 - 0.2 * a.cos()).clamp(0., 1.) as f32,
                    )
                })
                .collect(),
        });
    }
    plot
}

fn dynamic_eq(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new("Dynamic EQ", "Static / max");
    plot.diagram = crate::plugin::plot::dispatch::Diagram::Equalizer;
    p.frequency_axis(&mut plot);
    plot.baseline = 0.5;
    let y = |db: f64| ((24. - db) / 48.).clamp(0., 1.);
    plot.y = vec![
        (0., "+24".into()),
        (0.25, "+12".into()),
        (0.5, "0 dB".into()),
        (0.75, "−12".into()),
        (1., "−24".into()),
    ];
    let kinds = [
        BiquadKind::LowShelf,
        BiquadKind::Peak,
        BiquadKind::Peak,
        BiquadKind::HighShelf,
    ];
    let (mut statics, mut dynamics) = (Vec::with_capacity(4), Vec::with_capacity(4));
    for (i, kind) in kinds.into_iter().enumerate() {
        let b = i + 1;
        let (hz, q, gain) = (
            p.v(&format!("band{b}.freqHz")),
            p.v(&format!("band{b}.q")),
            p.v(&format!("band{b}.gainDb")),
        );
        let dyn_g = (gain + p.v(&format!("band{b}.dynDb"))).clamp(-24., 24.);
        statics.push(design(kind, p.sample_rate, hz, q, gain));
        dynamics.push(design(kind, p.sample_rate, hz, q, dyn_g));
        let q_spec = p
            .details
            .parameters
            .iter()
            .find(|v| v.spec.id == format!("band{b}.q"))
            .unwrap();
        plot.handles.push(Handle {
            label: b.to_string(),
            position: (hz_x(p, hz), y(gain) as f32),
            color: i + 1,
            x: Some(Axis::new(
                format!("band{b}.freqHz"),
                Range::frequency(p.hz_max()),
            )),
            y: Some(Axis::new(
                format!("band{b}.gainDb"),
                Range::linear(-24., 24.),
            )),
            auxiliary: Some(Axis::new(
                format!("band{b}.q"),
                Range::parameter(&q_spec.spec),
            )),
        });
    }
    let output = p.v("outputDb");
    plot.curve("Max Dynamic", 1, |x| {
        let hz = p.hz(x);
        y(dynamics
            .iter()
            .map(|c| response_db(*c, hz, p.sample_rate))
            .sum::<f64>()
            + output)
    });
    plot.curve("Static", 0, |x| {
        let hz = p.hz(x);
        y(statics
            .iter()
            .map(|c| response_db(*c, hz, p.sample_rate))
            .sum::<f64>()
            + output)
    });
    plot
}

fn dynamic_timing(p: &Input<'_>) -> Plot {
    let atk = p.v("attackMs");
    let rel = p.v("releaseMs").max(1.);
    let end = (atk + rel * 3.).max(10.);
    let mut plot = Plot::new(
        "Dynamic envelope",
        format!("Attack {atk:.1} ms · Release {rel:.0} ms"),
    );
    plot.x = vec![
        (0., "0".into()),
        (0.5, format!("{:.0} ms", end * 0.5)),
        (1., format!("{end:.0} ms")),
    ];
    plot.y = vec![(0., "1".into()), (1., "0".into())];
    plot.curve("Envelope", 0, |x| {
        let t = x * end;
        if t < atk {
            1. - t / atk.max(0.01)
        } else {
            1. - (-(t - atk) / rel).exp()
        }
    });
    plot
}

fn spectral_target(p: &Input<'_>) -> Plot {
    let profile = ["Neutral", "Warm", "Bright"][(p.v("profile").round() as usize).min(2)];
    let mode = if p.v("mode") >= 0.5 {
        "Balance"
    } else {
        "Tame peaks"
    };
    let mut plot = Plot::new(
        "Target tilt & focus",
        format!("{profile} · {mode} · crest {:.1} dB", p.v("crestDb")),
    );
    p.frequency_axis(&mut plot);
    plot.baseline = 0.5;
    plot.y = vec![(0., "+12 dB".into()), (0.5, "0".into()), (1., "−12".into())];
    let low_e = hz_x(p, p.v("focusLowHz"));
    let high_e = hz_x(p, p.v("focusHighHz")).max(low_e);
    plot.regions.push(Region {
        label: "Focus".into(),
        color: 0,
        rect: [low_e, 0., high_e - low_e, 1.],
    });
    for (label, id, pos, color) in [
        ("L", "focusLowHz", low_e, 1),
        ("H", "focusHighHz", high_e, 2),
    ] {
        plot.handles.push(Handle {
            label: label.into(),
            position: (pos, 0.2),
            color,
            x: Some(Axis::new(id, Range::frequency(p.hz_max()))),
            y: None,
            auxiliary: None,
        });
    }
    let slope = [-3.0, -4.2, -2.0][(p.v("profile").round() as usize).min(2)];
    let amt = p.v("amount");
    plot.curve("Target slope", 0, |x| {
        (12. - ((slope + 3.0) * (p.hz(x) / 1000.).log2() * amt).clamp(-12., 12.)) / 24.
    });
    plot
}
