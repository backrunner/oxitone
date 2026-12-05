//! Source-derived plots for multiband transient shaper and bus compressor.
use crate::{
    plugin::controls::parameter_drag::Range,
    plugin::plot::dispatch::{Input, Plot, Region, Trace},
    plugin::plot::graph::handle::{Axis, Handle},
};

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    if p.id() == "oxitone.multiband-transient" {
        vec![transient_bands(p), transient_contour(p)]
    } else {
        vec![bus_transfer(p), bus_release(p)]
    }
}

fn hz_x(p: &Input<'_>, hz: f64) -> f32 {
    Range::frequency(p.hz_max()).fraction(hz).clamp(0., 1.) as f32
}

fn transient_bands(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new(
        "Crossover bands",
        "Attack (solid) & Sustain (secondary) per LR4 band",
    );
    p.frequency_axis(&mut plot);
    plot.baseline = 0.5;
    plot.y = vec![(0., "+18 dB".into()), (0.5, "0".into()), (1., "−18".into())];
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
    let atk = ["lowAttackDb", "midAttackDb", "highAttackDb"];
    let sus = ["lowSustainDb", "midSustainDb", "highSustainDb"];
    for (i, name) in ["Low", "Mid", "High"].into_iter().enumerate() {
        plot.regions.push(Region {
            label: name.into(),
            color: i,
            rect: [edges[i], 0., edges[i + 1] - edges[i], 1.],
        });
        let ay = ((18. - p.v(atk[i])) / 36.).clamp(0., 1.) as f32;
        let sy = ((18. - p.v(sus[i])) / 36.).clamp(0., 1.) as f32;
        plot.traces.push(Trace {
            label: format!("{name} Atk"),
            color: i,
            points: vec![(edges[i], ay), (edges[i + 1], ay)],
        });
        plot.traces.push(Trace {
            label: String::new(),
            color: (i + 3) % 6,
            points: vec![(edges[i], sy), (edges[i + 1], sy)],
        });
    }
    plot
}

fn transient_contour(p: &Input<'_>) -> Plot {
    let atk_ms = p.v("attackMs");
    let rel_ms = p.v("releaseMs");
    let total = (atk_ms * 4. + rel_ms * 1.5).max(80.);
    let mut plot = Plot::new("Band transient shapes", "Normalized envelope preview");
    plot.x = vec![
        (0., "0".into()),
        (0.5, format!("{:.0} ms", total * 0.5)),
        (1., format!("{total:.0} ms")),
    ];
    plot.y = vec![(0., "+1".into()), (0.5, "0.5".into()), (1., "0".into())];
    for (i, (label, a, s)) in [
        ("Low", p.v("lowAttackDb"), p.v("lowSustainDb")),
        ("Mid", p.v("midAttackDb"), p.v("midSustainDb")),
        ("High", p.v("highAttackDb"), p.v("highSustainDb")),
    ]
    .into_iter()
    .enumerate()
    {
        plot.curve(label, i, |x| {
            let t = x * total;
            let dry = (t / atk_ms.max(0.2)).min(1.) * (-t / (rel_ms * 0.65).max(5.)).exp();
            let aw = (-((t - atk_ms) / (atk_ms * 1.2).max(0.5)).powi(2)).exp();
            let sw = (1. - aw) * (-t / (rel_ms * 2.).max(15.)).exp();
            let g = 10f64.powf((a * aw + s * sw + p.v("outputDb")) / 20.);
            1. - (dry * 0.65 * g).clamp(0., 1.)
        });
    }
    plot
}

fn bus_transfer(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new(
        "Bus glue transfer",
        format!(
            "Ratio {:.1}:1 · Parallel {:.0}%",
            p.v("ratio"),
            p.v("parallelMix") * 100.
        ),
    );
    plot.x = [
        (-72., "−72"),
        (-48., "−48"),
        (-24., "−24"),
        (0., "0"),
        (24., "+24"),
    ]
    .map(|(db, s)| (((db + 72.) / 96.) as f32, s.into()))
    .to_vec();
    plot.y = [
        (0., "+24"),
        (0.25, "0"),
        (0.5, "−24"),
        (0.75, "−48"),
        (1., "−72"),
    ]
    .map(|(y, s)| (y, s.into()))
    .to_vec();
    plot.curve("", 2, |x| 1. - x);
    let (thresh, ratio, knee, mix, makeup) = (
        p.v("thresholdDb"),
        p.v("ratio"),
        p.v("kneeDb"),
        p.v("parallelMix"),
        p.v("makeupDb"),
    );
    let eval = |inp: f64| {
        let over = inp - thresh;
        let gr = if knee > 0. && over.abs() <= knee * 0.5 {
            (1. / ratio - 1.) * (over + knee * 0.5).powi(2) / (2. * knee)
        } else if over > 0. {
            over * (1. / ratio - 1.)
        } else {
            0.
        };
        let wet_lin = 10f64.powf((inp + gr) / 20.);
        let dry_lin = 10f64.powf(inp / 20.);
        let out_db = 20. * (dry_lin * (1. - mix) + wet_lin * mix).max(1e-12).log10() + makeup;
        (24. - out_db) / 96.
    };
    plot.curve("Output", 0, |x| eval(-72. + 96. * x));
    let scale = Range::linear(-72., 24.);
    plot.handles.push(Handle {
        label: "T".into(),
        position: (
            scale.fraction(thresh).clamp(0., 1.) as f32,
            eval(thresh).clamp(0., 1.) as f32,
        ),
        color: 0,
        x: Some(Axis::new("thresholdDb", scale)),
        y: Some(Axis::new("makeupDb", scale)),
        auxiliary: Some(Axis::new("kneeDb", Range::linear(0., 18.))),
    });
    plot
}

fn bus_release(p: &Input<'_>) -> Plot {
    let atk = p.v("attackMs");
    let rel = p.v("releaseMs").max(1.);
    let auto = p.v("autoRelease") >= 0.5;
    let end = (atk + rel * if auto { 3.5 } else { 3.0 }).max(20.);
    let mut plot = Plot::new(
        "Release curve",
        if auto {
            "Dual-stage auto release"
        } else {
            "Fixed linear release"
        },
    );
    plot.x = vec![
        (0., "0".into()),
        (0.5, format!("{:.0} ms", end * 0.5)),
        (1., format!("{end:.0} ms")),
    ];
    plot.y = vec![(0., "1".into()), (1., "0".into())];
    plot.curve("Recovery", 0, |x| {
        let t = x * end;
        if t < atk {
            1. - t / atk.max(0.01)
        } else if auto {
            let dt = t - atk;
            0.6 * (1. - (-dt / (rel * 0.35)).exp()) + 0.4 * (1. - (-dt / (rel * 2.5)).exp())
        } else {
            1. - (-(t - atk) / rel).exp()
        }
    });
    plot
}
