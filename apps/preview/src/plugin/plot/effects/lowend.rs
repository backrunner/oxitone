//! Source-derived plots for bass enhancer and bass contour processors.
use crate::{
    plugin::controls::parameter_drag::Range,
    plugin::plot::dispatch::{Input, Plot, Region},
    plugin::plot::graph::handle::{Axis, Handle},
    plugin::plot::response_view::response_db,
};
use oxitone_dsp::biquad::{design, BiquadKind};

pub fn build(p: &Input<'_>) -> Vec<Plot> {
    match p.id() {
        "oxitone.bass-enhancer" => vec![bass_enhancer_band(p), bass_enhancer_shape(p)],
        "oxitone.isolator" => vec![isolator_response(p)],
        _ => vec![bass_contour_eq(p), bass_contour_focus(p)],
    }
}

fn hz_x(p: &Input<'_>, hz: f64) -> f32 {
    Range::frequency(p.hz_max()).fraction(hz).clamp(0., 1.) as f32
}

fn bass_enhancer_band(p: &Input<'_>) -> Plot {
    let fc = p.v("frequencyHz");
    let mut plot = Plot::new(
        "Low-end architecture",
        format!(
            "Cutoff {fc:.0} Hz · rumble {:.0} Hz · sub {:.0}%",
            p.v("rumbleHz"),
            p.v("subAmount") * 100.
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
    let q = std::f64::consts::FRAC_1_SQRT_2;
    let rhp = design(BiquadKind::Highpass, p.sample_rate, p.v("rumbleHz"), q, 0.);
    let hhp = design(BiquadKind::Highpass, p.sample_rate, fc * 1.15, q, 0.);
    let hlp = design(
        BiquadKind::Lowpass,
        p.sample_rate,
        (fc * 4.5).min(1200.),
        q,
        0.,
    );
    plot.curve("Rumble HPF", 2, |x| {
        (12. - 2. * response_db(rhp, p.hz(x), p.sample_rate)) / 36.
    });
    plot.curve("Harmonic band", 0, |x| {
        let hz = p.hz(x);
        let db = response_db(hhp, hz, p.sample_rate)
            + response_db(hlp, hz, p.sample_rate)
            + 20. * p.v("harmonics").max(1e-4).log10();
        (12. - db) / 36.
    });
    plot.handles.push(Handle {
        label: "F".into(),
        position: (hz_x(p, fc), (1. - p.v("harmonics")).clamp(0., 1.) as f32),
        color: 0,
        x: Some(Axis::new("frequencyHz", Range::frequency(p.hz_max()))),
        y: Some(Axis::new("harmonics", Range::linear(0., 1.))),
        auxiliary: None,
    });
    plot
}

fn bass_enhancer_shape(p: &Input<'_>) -> Plot {
    let mut plot = super::tone::transfer_shell(
        "Harmonic shaper",
        format!("Even / Odd {:+.0}%", p.v("character") * 100.),
    );
    let drive = 10f64.powf(p.v("driveDb") / 20.);
    let t = 0.5 * (p.v("character") + 1.);
    let harm = p.v("harmonics");
    let dry = p.v("dryLow");
    plot.curve("Low sum", 0, |x| {
        let s = x * 2. - 1.;
        let xd = s * drive;
        let even = (xd * xd) / (1. + xd * xd) * 1.6;
        let odd = xd.tanh() - xd / (1. + xd * xd);
        let wet = even * (1. - t) + odd * t;
        0.5 - (s * dry + wet * harm) / 4.
    });
    plot
}

fn bass_contour_eq(p: &Input<'_>) -> Plot {
    let fc = p.v("contourHz");
    let mut plot = Plot::new(
        "Push-pull contour",
        format!(
            "+{:.1} dB @ {fc:.0} Hz · −{:.1} dB @ {:.0} Hz",
            p.v("boostDb"),
            p.v("cutDb"),
            (fc * 2.1).min(450.)
        ),
    );
    p.frequency_axis(&mut plot);
    plot.baseline = 0.5;
    plot.y = vec![(0., "+18 dB".into()), (0.5, "0".into()), (1., "−18".into())];
    let boost = design(
        BiquadKind::LowShelf,
        p.sample_rate,
        fc,
        0.75,
        p.v("boostDb"),
    );
    let cut = design(
        BiquadKind::Peak,
        p.sample_rate,
        (fc * 2.1).min(450.),
        1.1,
        -p.v("cutDb"),
    );
    plot.curve("Sum", 0, |x| {
        let hz = p.hz(x);
        let db = response_db(boost, hz, p.sample_rate) + response_db(cut, hz, p.sample_rate);
        (18. - db) / 36.
    });
    plot.handles.push(Handle {
        label: "C".into(),
        position: (hz_x(p, fc), ((18. - p.v("boostDb")) / 36.) as f32),
        color: 0,
        x: Some(Axis::new("contourHz", Range::frequency(p.hz_max()))),
        y: Some(Axis::new("boostDb", Range::linear(-18., 18.))),
        auxiliary: None,
    });
    plot
}

fn bass_contour_focus(p: &Input<'_>) -> Plot {
    let mut plot = Plot::new(
        "Focus split & sub mono",
        format!(
            "Split {:.0} Hz · Smooth/Punch {:+.0}% · Mono {:.0}%",
            p.v("crossoverHz"),
            p.v("punch") * 100.,
            p.v("monoStrength") * 100.
        ),
    );
    p.frequency_axis(&mut plot);
    plot.y = vec![(0., "100%".into()), (0.5, "50%".into()), (1., "0%".into())];
    let edge = hz_x(p, p.v("crossoverHz"));
    plot.regions.push(Region {
        label: "Focused Low".into(),
        color: 0,
        rect: [0., 0., edge, 1.],
    });
    let mono = p.v("monoStrength");
    plot.curve(
        "Side width",
        1,
        |x| if (x as f32) < edge { mono } else { 0. },
    );
    plot
}

fn isolator_response(p: &Input<'_>) -> Plot {
    let low_hz = p.v("lowHz");
    let high_hz = p.v("highHz");
    let hp_hz = p.v("highpassHz");
    let lp_hz = p.v("lowpassHz");
    let mut plot = Plot::new(
        "3-band isolator & cuts",
        format!("Split {low_hz:.0} Hz / {high_hz:.0} Hz · HP {hp_hz:.0} Hz · LP {lp_hz:.0} Hz"),
    );
    p.frequency_axis(&mut plot);
    plot.baseline = 12. / 60.;
    plot.y = vec![
        (0., "+12 dB".into()),
        (12. / 60., "0".into()),
        (36. / 60., "−24".into()),
        (1., "−48".into()),
    ];
    let q = std::f64::consts::FRAC_1_SQRT_2;
    let hp = design(
        BiquadKind::Highpass,
        p.sample_rate,
        hp_hz.min(p.sample_rate * 0.45),
        q,
        0.,
    );
    let lp = design(
        BiquadKind::Lowpass,
        p.sample_rate,
        lp_hz.min(p.sample_rate * 0.45),
        q,
        0.,
    );
    let g_lo = if p.v("lowKill") >= 0.5 {
        0.
    } else {
        10f64.powf(p.v("lowGainDb") / 20.)
    };
    let g_mid = if p.v("midKill") >= 0.5 {
        0.
    } else {
        10f64.powf(p.v("midGainDb") / 20.)
    };
    let g_hi = if p.v("highKill") >= 0.5 {
        0.
    } else {
        10f64.powf(p.v("highGainDb") / 20.)
    };
    let use_hp = hp_hz > 20.01;
    let use_lp = lp_hz < 19999.0;
    plot.curve("Composite", 0, |x| {
        let hz = p.hz(x);
        let r_lo = (hz / low_hz).powi(4);
        let w_lo = 1. / (1. + r_lo);
        let w_up = r_lo / (1. + r_lo);
        let r_hi = (hz / high_hz).powi(4);
        let w_mid = w_up / (1. + r_hi);
        let w_hi = w_up * r_hi / (1. + r_hi);
        let mag = (w_lo * g_lo + w_mid * g_mid + w_hi * g_hi).max(1e-4);
        let mut db = 20. * mag.log10();
        if use_hp {
            db += 2. * response_db(hp, hz, p.sample_rate);
        }
        if use_lp {
            db += 2. * response_db(lp, hz, p.sample_rate);
        }
        ((12. - db) / 60.).clamp(0., 1.)
    });
    plot.handles.push(Handle {
        label: "L".into(),
        position: (
            hz_x(p, low_hz),
            ((12. - p.v("lowGainDb")) / 60.).clamp(0., 1.) as f32,
        ),
        color: 0,
        x: Some(Axis::new("lowHz", Range::frequency(p.hz_max()))),
        y: Some(Axis::new("lowGainDb", Range::linear(-48., 12.))),
        auxiliary: None,
    });
    plot.handles.push(Handle {
        label: "H".into(),
        position: (
            hz_x(p, high_hz),
            ((12. - p.v("highGainDb")) / 60.).clamp(0., 1.) as f32,
        ),
        color: 1,
        x: Some(Axis::new("highHz", Range::frequency(p.hz_max()))),
        y: Some(Axis::new("highGainDb", Range::linear(-48., 12.))),
        auxiliary: None,
    });
    plot
}
