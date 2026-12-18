//! Compression applied to a specified detector level. The step isolates the gain
//! smoother from the sidechain, makeup and ancillary modulation.
use crate::plugin::{
    controls::parameter_drag::Range,
    plot::{
        dispatch::{Diagram, Input, Plot},
        graph::handle::{Axis, Handle},
    },
};

pub(super) fn transfer(p: &Input<'_>, plot: &mut Plot) {
    plot.diagram = Diagram::Transfer {
        knee: (p.v("kneeDb") / 84.) as f32,
    };
    let output = super::dynamics::transfer(p, 0., 0);
    plot.detail = format!("0 dB in   {output:+.1} dB out");
}

pub(super) fn response(p: &Input<'_>) -> Plot {
    let depth = (p.v("makeupDb") - super::dynamics::transfer(p, 0., 0)).max(0.);
    let span = (depth * 1.08 / 6.).ceil().max(1.) * 6.;
    let mut plot = Plot::new("Gain reduction", format!("0 dB step   {depth:.1} dB"));
    plot.diagram = Diagram::GainStep;
    plot.baseline = 0.;
    plot.y = (0..=3)
        .map(|i| {
            let y = i as f64 / 3.;
            (
                y as f32,
                if i == 0 {
                    "0 dB".into()
                } else {
                    format!("−{:.0}", span * y)
                },
            )
        })
        .collect();
    let rise = Range::time_half(1000., 0.1, false);
    let fall = Range::time_half(10_000., 1., true);
    let attack = p.v("attackMs");
    let release = p.v("releaseMs");
    let full = 1. - (-1000. / attack).exp();
    let response = |x: f64| {
        let reduction = if x <= 0.5 {
            1. - (-rise.value(x) / attack).exp()
        } else {
            full * (-fall.value(x) / release).exp()
        };
        reduction * depth / span
    };
    plot.curve("", 0, response);
    for (name, range, title, ms) in [
        ("attackMs", rise, "A", attack),
        ("releaseMs", fall, "R", release),
    ] {
        let x = range.fraction(ms);
        plot.handles.push(Handle {
            label: title.into(),
            color: 0,
            position: (x as f32, response(x) as f32),
            x: Some(Axis::new(name, range)),
            y: None,
            auxiliary: None,
        });
    }
    plot.x = [
        (0., "0"),
        (rise.fraction(1.), "1 ms"),
        (rise.fraction(10.), "10 ms"),
        (rise.fraction(100.), "100 ms"),
        (0.5, "1 s"),
        (fall.fraction(10.), "10 ms"),
        (fall.fraction(100.), "100 ms"),
        (fall.fraction(1000.), "1 s"),
        (1., "10 s"),
    ]
    .map(|(x, s)| (x as f32, s.into()))
    .to_vec();
    plot
}

#[cfg(test)]
#[path = "../../../../tests/unit/plugin/plot/effects/compressor.rs"]
mod tests;
