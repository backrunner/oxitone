//! Static detector curves and timing diagrams, not measured gain-reduction meters.
use crate::plugin::plot::dispatch::{Input, Plot, Region};

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    if p.id() == "oxitone.transient-shaper" {
        return transient_plots(p);
    }
    let bands = matches!(p.id(), "oxitone.multiband" | "oxitone.multiband-dynamics");
    let mut plot = Plot::new(
        if bands {
            "Band dynamics"
        } else if matches!(p.id(), "oxitone.limiter" | "oxitone.maximizer") {
            "Ceiling target"
        } else {
            "Transfer"
        },
        "Input / output · static detector target",
    );
    plot.x = [
        (-72., "−72"),
        (-48., "−48"),
        (-24., "−24"),
        (0., "0 dB"),
        (12., "+12"),
    ]
    .map(|(db, s)| (((db + 72.) / 84.) as f32, s.into()))
    .to_vec();
    plot.y = [
        (0., "+12"),
        (1. / 7., "0 dB"),
        (3. / 7., "−24"),
        (5. / 7., "−48"),
        (1., "−72"),
    ]
    .map(|(y, s)| (y, s.into()))
    .to_vec();
    plot.curve("", 2, |x| 1. - x);
    if bands {
        for (band, name) in ["Low", "Mid", "High"].into_iter().enumerate() {
            plot.curve(name, band, |x| {
                (12. - transfer(p, -72. + 84. * x, band)) / 84.
            });
        }
    } else {
        plot.curve("Output", 0, |x| {
            (12. - transfer(p, -72. + 84. * x, 0)) / 84.
        });
        if p.id() == "oxitone.gate" {
            let threshold = (p.v("thresholdDb") + 72.) / 84.;
            let close = ((p.v("thresholdDb") - p.v("hysteresisDb") + 72.) / 84.).clamp(0., 1.);
            let end = threshold.clamp(0., 1.).max(close);
            plot.regions.push(Region {
                label: String::new(),
                rect: [close as f32, 0., (end - close) as f32, 1.],
                color: 1,
            });
            plot.detail = "Shaded range retains the current gate state".into();
        }
    }
    crate::plugin::plot::effects::dynamics_handles::transfer(p, &mut plot);
    if p.id() == "oxitone.compressor" {
        super::compressor::transfer(p, &mut plot);
        if p.v("lfoDepth") <= 0. {
            return vec![plot, super::compressor::response(p)];
        }
    }
    vec![plot, if bands { crossovers(p) } else { timing(p) }]
}
pub fn transfer(p: &Input<'_>, input: f64, band: usize) -> f64 {
    match p.id() {
        "oxitone.compressor" => {
            let over = input - p.v("thresholdDb");
            let knee = p.v("kneeDb");
            let gain = if knee > 0. && over.abs() <= knee / 2. {
                (1. / p.v("ratio") - 1.) * (over + knee / 2.).powi(2) / (2. * knee)
            } else {
                (1. / p.v("ratio") - 1.) * over.max(0.)
            };
            input + gain + p.v("makeupDb")
        }
        "oxitone.compactor" => {
            input
                + (p.v("thresholdDb") - input).max(0.).min(p.v("upwardDb"))
                    * ((input + 84.) / 18.).clamp(0., 1.)
                + p.v("outputDb")
        }
        "oxitone.gate" => {
            input
                + if input < p.v("thresholdDb") {
                    p.v("rangeDb")
                } else {
                    0.
                }
        }
        "oxitone.limiter" => {
            // Static envelope target; excludes oversampling and reconstruction reserve.
            (input + p.v("inputDb")).min(p.v("ceilingDb"))
        }
        "oxitone.maximizer" => {
            let ceil_db = p.v("ceilingDb");
            let pushed = input + (ceil_db - p.v("thresholdDb"));
            let amp = 10f64.powf(pushed / 20.);
            let ceil = 10f64.powf(ceil_db / 20.);
            let u = amp / ceil.max(1e-12);
            let inflated = if u <= 1. {
                1.5 * u - 0.5 * u * u * u
            } else {
                1.
            };
            let eff = amp * (1. - p.v("character")) + inflated * ceil * p.v("character");
            (20. * eff.max(1e-12).log10()).min(ceil_db)
        }
        _ => {
            let production = p.id() == "oxitone.multiband-dynamics";
            let lower = if production {
                [-42., -40., -44.][band]
            } else {
                p.v("lowerThresholdDb")
            };
            let upper = if production {
                [-24., -22., -26.][band]
            } else {
                p.v("upperThresholdDb")
            };
            let floor = if production {
                (input + 84.) / 18.
            } else {
                (input + 72.) / 12.
            };
            let up = (lower - input).max(0.).min(p.v("upwardDb")) * floor.clamp(0., 1.);
            let down = -(input - upper).max(0.) * (1. - 1. / p.v("downwardRatio"));
            let trim = p.v(["lowGainDb", "midGainDb", "highGainDb"][band]);
            let trim_db = if production {
                trim * p.v("depth")
            } else {
                20. * (1. + (10f64.powf(trim / 20.) - 1.) * p.v("depth")).log10()
            };
            input + (up + down) * p.v("depth") + trim_db + p.v("outputDb")
        }
    }
}
fn timing(p: &Input<'_>) -> Plot {
    if matches!(p.id(), "oxitone.compressor" | "oxitone.limiter") && p.v("lfoDepth") > 0.0 {
        return lfo_timing(p);
    }
    let attack = p.v("attackMs");
    let release = p.v("releaseMs").max(1.);
    let hold = p.v("holdMs");
    let end = (attack + hold + release * 4.).max(1.);
    let mut plot = Plot::new(
        "Envelope timing",
        if p.id() == "oxitone.compactor" {
            format!("Transient emphasis {:+.0}%", p.v("transient") * 100.)
        } else {
            "Unit-step timing schematic".into()
        },
    );
    plot.x = vec![
        (0., "0".into()),
        (0.5, format!("{:.0} ms", end / 2.)),
        (1., format!("{end:.0} ms")),
    ];
    plot.y = vec![(0., "1".into()), (1., "0".into())];
    plot.curve("Envelope", 0, |x| {
        let t = x * end;
        if t < attack {
            1. - t / attack.max(0.001)
        } else if t < attack + hold {
            0.
        } else if p.id() == "oxitone.gate" {
            ((t - attack - hold) / release).min(1.)
        } else {
            1. - (-(t - attack - hold) / release).exp()
        }
    });
    plot
}
fn crossovers(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new("Crossover bands", "Frequency split / band trim");
    p.frequency_axis(&mut plot);
    plot.y = vec![(0., "+18 dB".into()), (0.5, "0".into()), (1., "−18".into())];
    let edge = |hz: f64| ((hz / 20.).ln() / (p.hz_max() / 20.).ln()).clamp(0., 1.) as f32;
    let low_edge = edge(p.v("lowHz"));
    let high_edge = edge(p.v("highHz")).max(low_edge);
    let edges = [0., low_edge, high_edge, 1.];
    crate::plugin::plot::effects::dynamics_handles::crossovers(p, &mut plot, edges);
    for (i, name) in ["Low", "Mid", "High"].into_iter().enumerate() {
        plot.regions.push(Region {
            label: name.into(),
            color: i,
            rect: [edges[i], 0., edges[i + 1] - edges[i], 1.],
        });
        let gain = p.v(["lowGainDb", "midGainDb", "highGainDb"][i]);
        let gy = ((18. - gain) / 36.).clamp(0., 1.) as f32;
        plot.traces.push(crate::plugin::plot::dispatch::Trace {
            label: String::new(),
            color: i,
            points: vec![(edges[i], gy), (edges[i + 1], gy)],
        });
    }
    plot
}
fn transient_plots(p: &Input<'_>) -> Vec<Plot> {
    let atk_db = p.v("attackDb");
    let sus_db = p.v("sustainDb");
    let atk_ms = p.v("attackMs");
    let rel_ms = p.v("releaseMs");
    let total_ms = (atk_ms * 4. + rel_ms * 1.5).max(80.);
    let mut contour = Plot::new(
        "Transient contour",
        format!(
            "Attack {atk_db:+.1} dB · Sustain {sus_db:+.1} dB · Focus {:.0} Hz",
            p.v("detectorHz")
        ),
    );
    contour.x = vec![
        (0., "0".into()),
        (0.5, format!("{:.0} ms", total_ms * 0.5)),
        (1., format!("{total_ms:.0} ms")),
    ];
    contour.y = vec![(0., "+1".into()), (0.5, "0.5".into()), (1., "0".into())];
    let dry_at = |t: f64| {
        let rise = (t / atk_ms.max(0.2)).min(1.);
        let tail = (-t / (rel_ms * 0.65).max(5.)).exp();
        (rise * tail).clamp(0., 1.)
    };
    let delta_db_at = |t: f64| {
        let atk_win = (-((t - atk_ms) / (atk_ms * 1.2).max(0.5)).powi(2)).exp();
        let sus_win = (1. - atk_win) * (-t / (rel_ms * 2.).max(15.)).exp();
        atk_db * atk_win + sus_db * sus_win
    };
    contour.curve("Dry", 2, |x| 1. - dry_at(x * total_ms) * 0.65);
    contour.curve("Shaped", 0, |x| {
        let t = x * total_ms;
        let g = 10f64.powf((delta_db_at(t) + p.v("outputDb")) / 20.);
        1. - (dry_at(t) * 0.65 * g).clamp(0., 1.)
    });
    let mut gain = Plot::new("Gain delta", "Attack / sustain shaping over time");
    gain.x = contour.x.clone();
    gain.baseline = 0.5;
    gain.y = vec![(0., "+24 dB".into()), (0.5, "0".into()), (1., "−24".into())];
    gain.curve("Delta", 0, |x| (24. - delta_db_at(x * total_ms)) / 48.);
    vec![contour, gain]
}
fn lfo_timing(p: &Input<'_>) -> Plot {
    let seconds = crate::plugin::plot::effects::time::active_parameter(p.details, "rateSeconds");
    let period = p.v(if seconds { "rateSeconds" } else { "rateBeats" });
    let unit = if seconds { "s" } else { "beats" };
    let depth = p.v("lfoDepth");
    let shape = p.v("lfoShape").round() as u8;
    let lfo_phase = p.v("lfoPhase");
    let mut plot = Plot::new(
        "Periodic LFO duck",
        format!(
            "{period:.2} {unit} cycle · depth {:.0}% · phase {:.2}",
            depth * 100.,
            lfo_phase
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
    plot.curve("LFO Gain", 0, |x| {
        let phase = (x + lfo_phase).rem_euclid(1.0);
        let wave = oxitone_mixer::lfo_wave(shape, phase);
        let gain = 1.0 - depth * (1.0 - wave);
        1.0 - gain
    });
    plot
}
