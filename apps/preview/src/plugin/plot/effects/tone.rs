//! Source-derived plots for warmth, 3-band exciter & mastering tape machine.
use crate::{
    plugin::controls::parameter_drag::Range,
    plugin::plot::dispatch::{Input, Plot, Region, Trace},
    plugin::plot::effects::filter::math::one_pole_db,
    plugin::plot::graph::handle::{Axis, Handle},
    plugin::plot::response_view::response_db,
};
use oxitone_dsp::biquad::{design, BiquadKind};

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    match p.id() {
        "oxitone.warmth" => vec![warmth_transfer(p), warmth_eq(p)],
        "oxitone.exciter" => vec![exciter_bands(p), exciter_shape(p)],
        _ => vec![tape_transfer(p), tape_response(p)],
    }
}

fn hz_x(p: &Input<'_>, hz: f64) -> f32 {
    Range::frequency(p.hz_max()).fraction(hz).clamp(0., 1.) as f32
}

pub(crate) fn transfer_shell(title: &str, detail: String) -> Plot {
    let mut plot = Plot::new(title, detail);
    plot.baseline = 0.5;
    plot.x = vec![(0., "−1".into()), (0.5, "0".into()), (1., "+1".into())];
    plot.y = vec![
        (0., "+2".into()),
        (0.25, "+1".into()),
        (0.5, "0".into()),
        (0.75, "−1".into()),
        (1., "−2".into()),
    ];
    plot.curve("", 2, |x| 0.5 - (x * 2. - 1.) / 4.);
    plot
}

fn warmth_transfer(p: &Input<'_>) -> Plot {
    let name = ["Triode", "Transformer", "Velvet"][(p.v("character").round() as usize).min(2)];
    let mut plot = transfer_shell(
        "Saturation circuit",
        format!("{name} · blend {:.0}%", p.v("amount") * 100.),
    );
    let drive = 10f64.powf(p.v("driveDb") / 20.);
    let mode = p.v("character").round() as u8;
    let amt = p.v("amount");
    let out = 10f64.powf(p.v("outputDb") / 20.);
    plot.curve("Output", 0, |x| {
        let s = x * 2. - 1.;
        let xd = s * drive;
        let wet = match mode {
            1 => (xd * 1.22).tanh() + 0.12 * (((xd + 0.3).tanh() - 0.3f64.tanh()) - xd.tanh()),
            2 => 0.65 * xd.tanh() + 0.35 * (xd / (1. + xd.abs())),
            _ => ((xd + 0.35).tanh() - 0.35f64.tanh()) / 0.8866,
        };
        0.5 - ((s * (1. - amt) + wet * amt) * out) / 4.
    });
    plot
}

fn warmth_eq(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new(
        "Tone contour",
        format!(
            "Body {:+.1} dB @ {:.0} Hz · silk {:+.0}%",
            p.v("bodyDb"),
            p.v("bodyHz"),
            p.v("silk") * 100.
        ),
    );
    p.frequency_axis(&mut plot);
    plot.baseline = 0.5;
    plot.y = vec![(0., "+12 dB".into()), (0.5, "0".into()), (1., "−12".into())];
    let body = design(
        BiquadKind::LowShelf,
        p.sample_rate,
        p.v("bodyHz"),
        std::f64::consts::FRAC_1_SQRT_2,
        p.v("bodyDb"),
    );
    let silk = design(
        BiquadKind::HighShelf,
        p.sample_rate,
        6500.,
        std::f64::consts::FRAC_1_SQRT_2,
        p.v("silk") * 4.5,
    );
    plot.curve("Contour", 0, |x| {
        let hz = p.hz(x);
        let db = response_db(body, hz, p.sample_rate) + response_db(silk, hz, p.sample_rate);
        (12. - db) / 24.
    });
    plot
}

fn exciter_bands(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new(
        "3-Band harmonic excitation",
        format!(
            "Color {:+.0}% · ceiling {:.0} Hz",
            p.v("color") * 100.,
            p.v("lowpassHz")
        ),
    );
    p.frequency_axis(&mut plot);
    plot.y = vec![(0., "100%".into()), (0.5, "50%".into()), (1., "0%".into())];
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
    let amts = [p.v("lowAmount"), p.v("midAmount"), p.v("highAmount")];
    for (i, name) in ["Low", "Mid", "High"].into_iter().enumerate() {
        plot.regions.push(Region {
            label: name.into(),
            color: i,
            rect: [edges[i], 0., edges[i + 1] - edges[i], 1.],
        });
        let steps = if i == 2 { 96 } else { 1 };
        plot.traces.push(Trace {
            label: name.into(),
            color: i,
            points: (0..=steps)
                .map(|k| {
                    let x = edges[i] + (edges[i + 1] - edges[i]) * (k as f32 / steps as f32);
                    let lp = if i == 2 {
                        let db =
                            one_pole_db(p.hz(x.into()), p.v("lowpassHz"), p.sample_rate, 0., 1.);
                        10f64.powf(db / 20.)
                    } else {
                        1.
                    };
                    (x, (1. - amts[i] * lp) as f32)
                })
                .collect(),
        });
    }
    plot
}

fn exciter_shape(p: &Input<'_>) -> Plot {
    let mut plot = transfer_shell("High-band shaper", "Even / Odd harmonic transfer".into());
    let drive = 10f64.powf(p.v("highDriveDb") / 20.);
    let t = 0.5 * (p.v("color") + 1.);
    let amt = p.v("highAmount");
    let out = 10f64.powf(p.v("outputDb") / 20.);
    plot.curve("Output", 0, |x| {
        let s = x * 2. - 1.;
        let xd = s * drive;
        let wet = f64::from(oxitone_mixer::effects::color::exciter::shape(xd, t));
        0.5 - ((s + wet * amt) * out) / 4.
    });
    plot
}

fn tape_transfer(p: &Input<'_>) -> Plot {
    let ips = if p.v("speed") < 0.5 { 15 } else { 30 };
    let mut plot = transfer_shell(
        "Saturation",
        format!("{ips} ips · bias {:+.0}%", p.v("bias") * 100.),
    );
    let drive = 10f64.powf(p.v("driveDb") / 20.);
    let b = p.v("bias") * 0.45;
    let out = 10f64.powf(p.v("outputDb") / 20.);
    plot.curve("Output", 0, |x| {
        let s = x * 2. - 1.;
        let y = ((s * drive + b).tanh() - b.tanh()) * out;
        0.5 - y / 4.
    });
    plot
}

fn tape_response(p: &Input<'_>) -> Plot {
    let speed15 = p.v("speed") < 0.5;
    let bump_hz = p.v("headBumpHz") * if speed15 { 0.85 } else { 1. };
    let bump_db = p.v("headBumpDb")
        + if speed15 && p.v("headBumpDb") > 0. {
            1.2
        } else {
            0.
        };
    let tone = p.v("toneHz") * if speed15 { 0.82 } else { 1. };
    let mut plot = Plot::new(
        "Head response",
        format!(
            "Bump {bump_db:.1} dB @ {bump_hz:.0} Hz · HF comp {:.0}%",
            p.v("hfComp") * 100.
        ),
    );
    p.frequency_axis(&mut plot);
    plot.baseline = 1. / 3.;
    plot.y = vec![
        (0., "+12 dB".into()),
        (1. / 3., "0".into()),
        (2. / 3., "−12".into()),
        (1., "−24".into()),
    ];
    let bump = design(BiquadKind::Peak, p.sample_rate, bump_hz, 1.1, bump_db);
    let cutoff = tone.clamp(600., p.sample_rate * 0.45);
    plot.curve("Response", 0, |x| {
        let hz = p.hz(x);
        let lp = one_pole_db(hz, cutoff, p.sample_rate * 2., 0., 1.);
        (12. - (response_db(bump, hz, p.sample_rate) + lp)) / 36.
    });
    plot
}
