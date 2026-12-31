//! Transfer functions and explicitly labelled reference signals for creative processing.
use crate::plugin::plot::dispatch::{Input, Plot, Trace};
use std::f64::consts::{FRAC_PI_2, TAU};

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    match p.id() {
        "oxitone.pitch-shifter" | "oxitone.frequency-shifter" => vec![shift(p)],
        "oxitone.bitcrush" => vec![crush(p)],
        "oxitone.saturator" => vec![transfer(p)],
        _ => vec![transfer(p), shaped(p)],
    }
}
pub fn shape(p: &Input<'_>, sample: f64) -> f64 {
    let x = sample * 10f64.powf(p.v("driveDb") / 20.);
    let cubic = |x: f64| {
        if x.abs() <= 1. {
            x - x.powi(3) / 3.
        } else {
            x.signum() * 2. / 3.
        }
    };
    let y = match p.id() {
        "oxitone.clipper" => {
            if p.v("mode") < 0.5 {
                x.clamp(-1., 1.)
            } else {
                cubic(x)
            }
        }
        "oxitone.saturator" if p.v("curve") >= 0.5 => {
            if x.abs() <= 1.5 {
                x - x.powi(3) * 4. / 27.
            } else {
                x.signum()
            }
        }
        "oxitone.distortion" => match p.v("mode") as u8 {
            1 => x.clamp(-1., 1.),
            2 => (x * FRAC_PI_2).sin(),
            3 => (x + p.v("bias")).tanh() - p.v("bias").tanh(),
            _ => x.tanh(),
        },
        _ => x.tanh(),
    };
    y * 10f64.powf(p.v("outputDb") / 20.)
}
fn transfer(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new(
        "Waveshaping",
        "Static input / output · before bandwidth filtering",
    );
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
    plot.curve("Output", 0, |x| 0.5 - shape(p, x * 2. - 1.) / 4.);
    plot
}
/// The same curve applied to a sine at 0 dBFS.
fn shaped(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new(
        "Shaped sine",
        "0 dBFS reference · before bandwidth filtering",
    );
    plot.baseline = 0.5;
    plot.x = [0., 0.5, 1.]
        .map(|x| (x, format!("{:.0}°", x * 720.)))
        .to_vec();
    plot.y = vec![(0., "+1.5".into()), (0.5, "0".into()), (1., "−1.5".into())];
    let sine = |x: f64| (TAU * 2. * x).sin();
    plot.curve("Input", 2, |x| 0.5 - sine(x) / 3.);
    plot.curve("Output", 0, |x| 0.5 - shape(p, sine(x)) / 3.);
    plot
}
fn crush(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new(
        "Digital texture",
        "1 kHz reference · before reconstruction filter",
    );
    plot.x = vec![(0., "0".into()), (0.5, "2 ms".into()), (1., "4 ms".into())];
    plot.y = vec![(0., "+1".into()), (0.5, "0".into()), (1., "−1".into())];
    plot.curve("Input", 2, |x| 0.5 - 0.4 * (TAU * x * 4.).sin());
    plot.baseline = 0.5;
    use oxitone_mixer::effects::color::bitcrush::{Crush, SampleHold};
    let controls = Crush {
        rate_hz: p.v("rateHz"),
        bits: p.v("bits"),
        jitter: p.v("jitter"),
        drive_db: p.v("driveDb"),
        fold: p.v("mode") >= 0.5,
    };
    let mut hold = SampleHold::default();
    let gain = 10f64.powf(p.v("outputDb") / 20.) as f32;
    let duration = p.sample_rate * 0.004;
    let mut points = vec![];
    let mut previous = None;
    for i in 0..duration.ceil() as usize {
        let x = i as f64 / duration;
        let input = (0.8 * (TAU * x * 4.).sin()) as f32;
        let value = hold.step([input; 2], p.sample_rate, &controls)[0] * gain;
        let y = (0.5 - value * 0.5).clamp(0., 1.);
        if previous != Some(y) {
            if let Some(last) = previous {
                points.push((x as f32, last));
            }
            points.push((x as f32, y));
            previous = Some(y);
        }
    }
    if let Some(last) = previous {
        points.push((1., last));
    }
    plot.traces.push(Trace {
        label: "Output".into(),
        color: 0,
        points,
    });
    plot
}
fn shift(p: &Input<'_>) -> Plot {
    let pitch = p.id() == "oxitone.pitch-shifter";
    let mode = if pitch { p.v("mode").round() as u8 } else { 2 };
    if pitch && mode != 2 {
        let (semis, detail) = if mode == 1 {
            let source = p.v("sourceHz").max(20.);
            let requested = p.v("targetHz") / source;
            let ratio = requested.clamp(0.25, 4.);
            let semis = 12. * ratio.log2();
            let limit = if requested == ratio { "" } else { " · limit" };
            let detail = format!(
                "{source:.1} → {:.1} Hz ({semis:+.2} st){limit}",
                source * ratio
            );
            (semis, detail)
        } else {
            let semis = p.v("semitones") + p.v("cents") / 100.;
            (semis, format!("{semis:+.2} semitones · duration preserved"))
        };
        let mut plot = Plot::new("Pitch mapping", detail);
        plot.x = [0, 36, 60, 84, 127]
            .map(|n| (n as f32 / 127., crate::piano::layout::note_name(n)))
            .to_vec();
        plot.y = [0, 36, 60, 84, 127]
            .map(|n| (1. - n as f32 / 127., crate::piano::layout::note_name(n)))
            .to_vec();
        plot.curve("Input", 2, |x| 1. - x);
        plot.curve("Output", 0, |x| 1. - (x * 127. + semis) / 127.);
        return plot;
    }
    let shift_hz = p.v("shiftHz");
    let stereo_hz = if pitch { 0. } else { p.v("stereoHz") };
    let mut plot = Plot::new(
        "Frequency translation",
        format!("{shift_hz:+.1} Hz · linear frequency shift"),
    );
    plot.x = vec![(0., "0".into()), (0.5, "1k".into()), (1., "2 kHz".into())];
    let low = (shift_hz - stereo_hz.abs() * 0.5).min(0.);
    let high = (2000. + shift_hz + stereo_hz.abs() * 0.5).max(2000.);
    plot.y = (0..=4)
        .map(|i| {
            let y = i as f64 / 4.;
            (
                y as f32,
                format!("{:.1}k", (high - y * (high - low)) / 1000.),
            )
        })
        .collect();
    plot.curve("Input", 2, |x| (high - x * 2000.) / (high - low));
    if stereo_hz == 0. {
        plot.curve("Output", 0, |x| {
            (high - (x * 2000. + shift_hz)) / (high - low)
        });
        return plot;
    }
    for ch in 0..2 {
        plot.curve(["L", "R"][ch], ch, |x| {
            (high - (x * 2000. + shift_hz + (ch as f64 * 2. - 1.) * stereo_hz * 0.5)) / (high - low)
        });
    }
    plot
}
