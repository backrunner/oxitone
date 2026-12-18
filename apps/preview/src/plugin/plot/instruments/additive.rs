//! Harmonic bar graph and amplitude/damping envelope plot for `oxitone.additive@1.0.0`.
use crate::plugin::plot::dispatch::{Input, Plot, Region, Trace};

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    vec![spectrum_plot(p), envelope_plot(p)]
}

fn spectrum_plot(p: &Input<'_>) -> Plot {
    let raw: Vec<f64> = oxitone_instruments::additive::parameter_specs()
        .iter()
        .map(|spec| p.v(&spec.id))
        .collect();
    let bins = oxitone_instruments::additive::preview_spectrum(&raw, p.sample_rate);
    let count = bins.len().max(1);
    let peak = bins.iter().fold(0.001f32, |acc, &(_, a)| acc.max(a));

    let mut plot = Plot::new(
        "Harmonic spectrum",
        format!("{count} partials · C4 reference"),
    );
    plot.diagram = crate::plugin::plot::dispatch::Diagram::Harmonics;
    plot.x = vec![
        (0.0, "H1".into()),
        (0.5, format!("H{}", (count / 2).max(1))),
        (1.0, format!("H{count}")),
    ];
    plot.y = vec![
        (0.0, "100%".into()),
        (0.5, "50%".into()),
        (1.0, "0%".into()),
    ];
    let width = (1.0 / count as f32).clamp(0.008, 0.25);
    let mut contour = Vec::with_capacity(count);
    for (i, &(_, amp)) in bins.iter().enumerate() {
        let h = (amp / peak).clamp(0.0, 1.0);
        let x = i as f32 / count as f32;
        plot.regions.push(Region {
            label: if i == 0 || (i + 1) % 8 == 0 {
                format!("H{}", i + 1)
            } else {
                String::new()
            },
            color: i % 2,
            rect: [x, 1.0 - h, width * 0.85, h],
        });
        contour.push((x + width * 0.4, 1.0 - h));
    }
    plot.traces.push(Trace {
        label: "Contour".into(),
        color: 0,
        points: contour,
    });
    plot
}

fn envelope_plot(p: &Input<'_>) -> Plot {
    let (a, d, s, r) = (
        p.v("amp.attack").max(0.),
        p.v("amp.decay").max(0.),
        p.v("amp.sustain").clamp(0., 1.),
        p.v("amp.release").max(0.),
    );
    let hold = (a + d + r).max(0.1) * 0.3;
    let end = (a + d + hold + r).max(0.001);
    let mut plot = Plot::new("Amplitude & harmonic decay", "ADSR · upper-partial damping");
    plot.x = vec![(0., "0".into()), (1., format!("{end:.2} s"))];
    plot.y = vec![(0., "1".into()), (0.5, "0.5".into()), (1., "0".into())];
    plot.traces.push(Trace {
        label: "Amp".into(),
        color: 0,
        points: [(0., 0.), (a, 1.), (a + d, s), (a + d + hold, s), (end, 0.)]
            .map(|(t, y)| ((t / end) as f32, (1. - y) as f32))
            .to_vec(),
    });
    let damp = p.v("harmonicDecay").clamp(0., 1.);
    let amp_at = |t: f64| {
        if t < a {
            if a <= 0. {
                1.
            } else {
                (t / a).clamp(0., 1.)
            }
        } else if t < a + d {
            if d <= 0. {
                s
            } else {
                1. - (1. - s) * ((t - a) / d).clamp(0., 1.)
            }
        } else if t <= a + d + hold {
            s
        } else if r <= 0. {
            0.
        } else {
            s * (1. - ((t - a - d - hold) / r).clamp(0., 1.))
        }
    };
    plot.curve("Upper partials", 1, |x| {
        let t = x * end;
        1. - (amp_at(t) * (-damp * 6.0 * t).exp()).clamp(0., 1.)
    });
    plot
}
