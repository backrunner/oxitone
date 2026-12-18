//! Vector-field and phase diagrams for stereo utility, spreader, and balance tools.
use crate::plugin::plot::dispatch::{Input, Plot, Trace};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_4, PI, TAU};

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    if p.id() == "oxitone.balance" {
        vec![stereo(p), phase_alignment(p)]
    } else {
        vec![stereo(p)]
    }
}

fn route_and_pan(p: &Input<'_>, l: f64, r: f64) -> (f64, f64) {
    let (mut l, mut r) = match p.v("channelMode").round() as u8 {
        1 => (r, l),
        2 => (l, l),
        3 => (r, r),
        4 => {
            let s = 0.5 * (l - r);
            (s, -s)
        }
        _ => (l, r),
    };
    if p.v("invertLeft") >= 0.5 {
        l = -l;
    }
    if p.v("invertRight") >= 0.5 {
        r = -r;
    }
    let w = p.v("width");
    let m = 0.5 * (l + r);
    let s = 0.5 * (l - r) * w;
    l = m + s;
    r = m - s;
    let pan = p.v("pan");
    if pan < 0. {
        l += r * (-pan).sqrt() * FRAC_1_SQRT_2;
        r *= (1. + pan).sqrt();
    } else if pan > 0. {
        r += l * pan.sqrt() * FRAC_1_SQRT_2;
        l *= (1. - pan).sqrt();
    }
    let bal = p.v("balance");
    let g = 10f64.powf(p.v("gainDb") / 20.);
    (
        l * (1. - bal.max(0.)).sqrt() * g,
        r * (1. + bal.min(0.)).sqrt() * g,
    )
}

fn stereo(p: &Input<'_>) -> Plot {
    let utility = p.id() == "oxitone.utility";
    let balance = p.id() == "oxitone.balance";
    let mut width = p.v("width");
    if utility && p.v("mono") >= 0.5 {
        width = 0.;
    }
    let gain = if utility {
        10f64.powf(p.v("gainDb") / 20.)
    } else {
        1.
    };
    let mut plot = Plot::new(
        "Stereo field",
        if utility {
            "M/S reference circle · width / gain".into()
        } else if balance {
            "Balance, pan, routing & M/S projection".into()
        } else {
            format!(
                "High-band M/S reference · bass mono below {:.0} Hz",
                p.v("bassMonoHz")
            )
        },
    );
    plot.diagram = crate::plugin::plot::dispatch::Diagram::Stereo;
    plot.x = vec![
        (0., "−Side".into()),
        (0.5, "0".into()),
        (1., "+Side".into()),
    ];
    plot.y = vec![(0., "+Mid".into()), (0.5, "0".into()), (1., "−Mid".into())];
    for (label, output, color) in [("Input", false, 2), ("Output", true, 0)] {
        plot.traces.push(Trace {
            label: label.into(),
            color,
            points: (0..=192)
                .map(|i| {
                    let angle = i as f64 / 192. * TAU;
                    let in_l = angle.cos() + angle.sin();
                    let in_r = angle.cos() - angle.sin();
                    let (side, mid) = if output && balance {
                        let (l, r) = route_and_pan(p, in_l, in_r);
                        (0.5 * (l - r), 0.5 * (l + r))
                    } else {
                        let scale = if output { width } else { 1. };
                        let g = if output { gain } else { 1. };
                        (angle.sin() * scale * g, angle.cos() * g)
                    };
                    (
                        (0.5 + 0.2 * side).clamp(0., 1.) as f32,
                        (0.5 - 0.2 * mid).clamp(0., 1.) as f32,
                    )
                })
                .collect(),
        });
    }
    plot
}

fn phase_alignment(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new(
        "Phase alignment",
        format!(
            "Cascaded allpass @ {:.0} Hz · amount {:+.0}%",
            p.v("phaseHz"),
            p.v("phaseAmount") * 100.
        ),
    );
    p.frequency_axis(&mut plot);
    plot.baseline = 0.5;
    plot.y = vec![
        (0., "+360°".into()),
        (0.5, "0°".into()),
        (1., "−360°".into()),
    ];
    let f0 = p.v("phaseHz");
    let amt = p.v("phaseAmount").clamp(-1., 1.);
    let nyq_guard = (p.sample_rate * 0.49).max(20.);
    let w0_half = (PI * f0.clamp(20., nyq_guard) / p.sample_rate).clamp(1e-6, 1.56);
    let alpha = (FRAC_PI_4 * amt.abs()).tan() / w0_half.tan();
    plot.curve("Phase shift", 0, |x| {
        let hz = p.hz(x).clamp(20., nyq_guard);
        let wh = (PI * hz / p.sample_rate).clamp(1e-6, 1.56);
        let signed_rad = if amt.abs() < 1e-6 {
            0.
        } else {
            -amt.signum() * 4. * (alpha * wh.tan()).atan()
        };
        (0.5 - signed_rad / (2. * TAU)).clamp(0., 1.)
    });
    plot
}
