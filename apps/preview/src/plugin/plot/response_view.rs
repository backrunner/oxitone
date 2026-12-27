use crate::{
    app::preview::alpha,
    plugin::plot::visuals::{caption, grid, trace},
    ui::theme::Theme,
};
use gpui::{prelude::*, *};
use oxitone_dsp::biquad::{design, resonance_q, BiquadCoeffs, BiquadKind};

pub fn response_db(c: BiquadCoeffs, frequency: f64, sample_rate: f64) -> f64 {
    let w = std::f64::consts::TAU * frequency / sample_rate;
    let numerator = (c.b0 + c.b1 * w.cos() + c.b2 * (2. * w).cos()).powi(2)
        + (c.b1 * w.sin() + c.b2 * (2. * w).sin()).powi(2);
    let denominator = (1. + c.a1 * w.cos() + c.a2 * (2. * w).cos()).powi(2)
        + (c.a1 * w.sin() + c.a2 * (2. * w).sin()).powi(2);
    10. * (numerator / denominator.max(1e-30)).max(1e-12).log10()
}
pub fn filter(values: &[f64], theme: Theme, sample_rate: f64) -> Div {
    let mode = values[0] as usize;
    let kind = [
        BiquadKind::Lowpass,
        BiquadKind::Highpass,
        BiquadKind::Bandpass,
    ][mode.min(2)];
    let cutoff = values[1].clamp(10., sample_rate / 2. - 1.);
    let coeffs = design(kind, sample_rate, cutoff, resonance_q(values[2]), 0.);
    let maximum = 20_000f64.min(sample_rate * 0.49);
    let names = [
        "LOW PASS · 12 dB",
        "HIGH PASS · 12 dB",
        "BAND PASS",
        "BYPASS",
    ];
    div()
        .w_full()
        .rounded_md()
        .bg(rgb(theme.scope))
        .mb_2()
        .overflow_hidden()
        .child(caption(
            names[mode.min(3)].into(),
            if mode == 3 {
                "0 dB".into()
            } else {
                format!("{cutoff:.0} Hz")
            },
            theme,
        ))
        .child(
            canvas(
                |_, _, _| {},
                move |at, _, window, _| {
                    let at = Bounds::new(
                        at.origin + point(px(12.), px(0.)),
                        size((at.size.width - px(24.)).max(px(1.)), at.size.height),
                    );
                    grid(at, theme, window);
                    let points: Vec<_> = (0..=192)
                        .map(|i| {
                            let x = i as f64 / 192.;
                            if mode == 3 {
                                return (x as f32, 1. / 3.);
                            }
                            let hz = 20. * (maximum / 20.).powf(x);
                            (
                                x as f32,
                                ((24. - response_db(coeffs, hz, sample_rate)) / 72.).clamp(0., 1.)
                                    as f32,
                            )
                        })
                        .collect();
                    crate::plugin::plot::graph::paint::area(
                        at,
                        &points,
                        1. / 3.,
                        alpha(theme.accent, 0.13),
                        window,
                    );
                    crate::plugin::plot::visuals::beam(
                        at,
                        points.into_iter(),
                        theme.accent,
                        1.9,
                        window,
                    );
                },
            )
            .w_full()
            .h(px(152.)),
        )
        .child(caption(
            "20 Hz    ·    1 kHz    ·    20 kHz".into(),
            "+24 / −48 dB".into(),
            theme,
        ))
}
pub fn lfo(values: &[f64], theme: Theme) -> Div {
    let (shape, rate, phase) = (values[0] as usize, values[1], values[2]);
    let samples = (0..=192)
        .map(|i| oxitone_instruments::wavetable::lfo_value(shape, i as f64 / 192. + phase) as f32)
        .collect();
    shape_view(
        samples,
        format!("{rate:.2} Hz"),
        format!("Cycle {:.3} s", 1. / rate.max(0.01)),
        theme,
    )
}

pub fn drawn_lfo(id: &str, details: &crate::plugin::details::PluginDetails, theme: Theme) -> Div {
    let value = |key: &str| {
        crate::plugin::layout::synth::visibility::value(details, &format!("{id}.{key}"))
    };
    let points: Vec<_> = (1..=value("count") as usize)
        .map(|i| value(&format!("point{i}")) as f32)
        .collect();
    let once = value("mode") == 1.;
    let samples = oxitone_instruments::wavetable::preview_drawn_lfo(
        &points,
        once,
        value("interpolation") == 1.,
    );
    shape_view(
        samples,
        format!("{} beats", value("beats")),
        if once { "One shot" } else { "Loop" }.into(),
        theme,
    )
}

fn shape_view(samples: Vec<f32>, rate: String, duration: String, theme: Theme) -> Div {
    div()
        .w_full()
        .rounded_md()
        .bg(rgb(theme.scope))
        .mb_2()
        .overflow_hidden()
        .child(caption("NOTE TRIGGER".into(), rate, theme))
        .child(
            canvas(
                |_, _, _| {},
                move |at, _, window, _| {
                    grid(at, theme, window);
                    let points: Vec<_> = samples
                        .iter()
                        .enumerate()
                        .map(|(i, &sample)| (i as f32 / 192., 0.5 - sample * 0.42))
                        .collect();
                    crate::plugin::plot::graph::paint::area(
                        at,
                        &points,
                        0.5,
                        alpha(theme.tracks[2], 0.14),
                        window,
                    );
                    trace(
                        at,
                        points.into_iter(),
                        rgb(theme.tracks[2]).into(),
                        2.,
                        window,
                    );
                },
            )
            .w_full()
            .h(px(124.)),
        )
        .child(caption("−1    /    0    /    +1".into(), duration, theme))
}

pub fn interactive_filter(
    element: Div,
    mode: &str,
    cutoff: &str,
    resonance: &str,
    this: &crate::plugin::panel::window::PluginWindow,
    cx: &mut Context<crate::plugin::panel::window::PluginWindow>,
) -> Div {
    use crate::{
        plugin::controls::parameter_drag::Range,
        plugin::plot::graph::handle::{Axis, Handle},
    };
    let details = this.details.as_ref().unwrap();
    let p = |id: &str| {
        details
            .parameters
            .iter()
            .find(|p| !p.host && p.spec.id == id)
            .unwrap()
    };
    if (p(mode).value.round() as usize) == 3 {
        return element;
    }
    let range = Range::frequency(20_000f64.min(this.project.snapshot.sample_rate as f64 * 0.49));
    let sample_rate = this.project.snapshot.sample_rate as f64;
    let hz = p(cutoff).value.clamp(10., sample_rate / 2. - 1.);
    let kind = [
        BiquadKind::Lowpass,
        BiquadKind::Highpass,
        BiquadKind::Bandpass,
    ][(p(mode).value as usize).min(2)];
    let gain = response_db(
        design(kind, sample_rate, hz, resonance_q(p(resonance).value), 0.),
        hz,
        sample_rate,
    );
    let handle = Handle {
        auxiliary: None,
        label: "F".into(),
        position: (
            range.fraction(p(cutoff).value) as f32,
            ((24. - gain) / 72.) as f32,
        ),
        color: 0,
        x: Some(Axis::new(cutoff, range)),
        y: Some(Axis::new(resonance, Range::parameter(&p(resonance).spec))),
    };
    element.relative().child(
        div()
            .absolute()
            .left(px(12.))
            .right(px(12.))
            .top(px(24.))
            .h(px(152.))
            .child(crate::plugin::plot::graph::handle::overlay(
                &[handle],
                this,
                cx,
            )),
    )
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/response_view.rs"]
mod tests;
