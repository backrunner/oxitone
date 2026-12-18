//! Source diagrams for the stereo delay and feedback delay network.
//! Echo gain is the feedback multiplier, before wet filtering or dynamics.
use super::time::active_parameter;
use crate::plugin::{
    controls::parameter_drag::Range,
    plot::{
        dispatch::{Diagram, Input, Plot, Trace},
        graph::handle::{Axis, Handle},
    },
};

pub(super) fn echoes(p: &Input<'_>) -> Plot {
    let seconds = active_parameter(p.details, "timeSeconds");
    let interval = p.v(if seconds { "timeSeconds" } else { "timeBeats" });
    let unit = if seconds { "s" } else { "beats" };
    let offset = p.v("stereoOffset");
    let ping = p.v("pingPong") >= 0.5;
    let feedback = p.v("feedback");
    let mut plot = Plot::new(
        if ping {
            "Ping-pong delay"
        } else {
            "Stereo delay"
        },
        format!(
            "{interval:.3} {unit} · feedback {:.0}% · right offset {:+.0}% · nominal repeats",
            feedback * 100.,
            offset * 100.
        ),
    );
    plot.diagram = Diagram::Echoes;
    plot.x = (0..=5)
        .map(|i| {
            (
                i as f32 / 5.,
                format!("{:.2} {unit}", interval * i as f64 * 2.),
            )
        })
        .collect();
    let gain = Range::echo_gain();
    let level = |amplitude| 1. - gain.fraction(amplitude) as f32;
    plot.y = [0., -20., -40., -60.]
        .into_iter()
        .map(|db| (level(10f64.powf(db / 20.)), format!("{db} dB")))
        .chain([(1., "−∞".into())])
        .collect();
    // Offsets accumulate on each pass through the right delay line. The
    // horizontal scale reserves enough space for eight +25% repeats.
    for ch in 0..2 {
        let points = (1..=8)
            .filter(|n| !ping || (n - 1) % 2 == ch)
            .map(|n| {
                let right = if ping { n / 2 } else { n * ch };
                let x = (n as f64 + right as f64 * offset) / 10.;
                (x as f32, level(feedback.powi(n as i32 - 1)))
            })
            .collect();
        plot.traces.push(Trace {
            label: ["Left", "Right"][ch].into(),
            color: ch,
            points,
        });
    }
    plot.handles.push(Handle {
        label: "R".into(),
        position: (
            ((2. + offset * if ping { 1. } else { 2. }) / 10.) as f32,
            level(feedback),
        ),
        color: 1,
        x: Some(Axis::new(
            "stereoOffset",
            if ping {
                Range::linear(-2., 8.)
            } else {
                Range::linear(-1., 4.)
            },
        )),
        y: Some(Axis::new("feedback", gain)),
        auxiliary: None,
    });
    plot
}

pub(super) fn reverb(p: &Input<'_>) -> Vec<Plot> {
    let time = p.v("decaySeconds");
    let damping = p.v("damping");
    let width = p.v("width");
    let predelay = p.v("predelayMs") / 1000.;
    let mut stage = Plot::new(
        "Space",
        format!(
            "Decay {time:.2} s · damping {:.0}% · width {width:.2}×",
            damping * 100.
        ),
    );
    stage.diagram = Diagram::Room {
        width: width as f32,
    };
    let range = Range::logarithmic(0.1, 12.);
    stage.x = [0.1, 0.3, 1., 3., 12.]
        .map(|t| (range.fraction(t) as f32, format!("{t} s")))
        .to_vec();
    stage.y = vec![(0., "100%".into()), (0.5, "50%".into()), (1., "0%".into())];
    stage.handles.push(Handle {
        position: (
            range.fraction(time).clamp(0., 1.) as f32,
            1. - damping as f32,
        ),
        label: "D".into(),
        color: 0,
        x: Some(Axis::new("decaySeconds", range)),
        y: Some(Axis::new("damping", Range::linear(0., 1.))),
        auxiliary: None,
    });

    let (hz, high) =
        oxitone_mixer::effects::space::reverb::damping_target(time, damping, p.sample_rate);
    let end = time + predelay;
    let mut decay = Plot::new(
        "Decay by frequency",
        format!("RT60 · {:.0} ms predelay", predelay * 1000.),
    );
    let start = (predelay / end) as f32;
    decay.diagram = Diagram::Decay { start };
    decay.x = (0..=4)
        .map(|i| (i as f32 / 4., format!("{:.2} s", end * i as f64 / 4.)))
        .collect();
    let scale = Range::frequency(p.hz_max());
    decay.y = [20., 100., 1000., p.hz_max()]
        .into_iter()
        .map(|hz| {
            let label = if hz >= 1000. {
                format!("{:.1}k", hz / 1000.)
            } else {
                format!("{hz:.0}")
            };
            (1. - scale.fraction(hz) as f32, label)
        })
        .collect();
    let seconds =
        oxitone_mixer::effects::space::reverb::decay_profile(time, damping, p.sample_rate);
    decay.traces.push(Trace {
        label: format!("Low · {time:.2} s"),
        color: 0,
        points: (0..=128)
            .map(|i| {
                let u = i as f64 / 128.;
                (
                    ((predelay + seconds(scale.value(u))) / end).min(1.) as f32,
                    1. - u as f32,
                )
            })
            .collect(),
    });
    let y = 1. - scale.fraction(hz) as f32;
    decay.traces.push(Trace {
        label: format!("{:.1} kHz · {high:.2} s", hz / 1000.),
        color: 3,
        points: vec![(start, y), (((predelay + high) / end).min(1.) as f32, y)],
    });
    vec![stage, decay]
}
