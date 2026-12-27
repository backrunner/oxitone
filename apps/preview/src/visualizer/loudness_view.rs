//! A single aligned meter bridge and 100 ms loudness history. Missing samples are gaps.
use super::{
    loudness::{LoudnessState, MAX_HISTORY},
    plot_area::PlotArea,
    Params,
};
use crate::{
    app::preview::alpha,
    plugin::{
        controls::parameter_drag::Range,
        panel::window::PluginWindow,
        plot::{
            graph::{labels::text, paint::area},
            visuals::trace,
        },
    },
    ui::{
        theme::{numeric_font, Theme},
        tokens::font,
    },
};
use gpui::{prelude::*, *};

const PLOT: PlotArea = PlotArea {
    left: 38.,
    top: 16.,
    right: 66.,
    bottom: 28.,
};

pub fn view(
    state: Option<&LoudnessState>,
    p: &Params<'_>,
    this: &PluginWindow,
    cx: &Context<PluginWindow>,
) -> Div {
    let t = this.screen_theme();
    let target = p.v("targetLufs", -14.);
    let span = p.v("rangeDb", 48.).max(12.);
    let max_pts = (p.v("historySeconds", 15.) * 10.)
        .round()
        .clamp(10., MAX_HISTORY as f64) as usize;
    let history = state.map(|s| s.tail_history(max_pts)).unwrap_or_default();
    let silent = f32::NEG_INFINITY;
    let (m, s, i, tp, crest) = state.map_or(
        (silent, silent, silent, silent, silent),
        LoudnessState::metrics,
    );
    let compact = this.width < 650.;
    let mut meters = div()
        .flex()
        .w_full()
        .flex_shrink_0()
        .border_b_1()
        .border_color(rgb(t.border));
    for (idx, (title, unit, val, color, range)) in [
        ("Integrated", "LUFS", i, t.gold, span as f32),
        ("Momentary", "LUFS", m, t.accent, span as f32),
        ("Short-term", "LUFS", s, t.secondary, span as f32),
        (
            "True peak",
            "dBTP",
            tp,
            if tp > 0. { t.danger } else { t.text },
            36.,
        ),
        (
            "Crest",
            "dB",
            if tp.is_finite() { crest } else { silent },
            t.muted,
            40.,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let value = if val.is_finite() {
            format!("{val:.1}")
        } else if idx == 4 {
            "—".into()
        } else {
            "−∞".into()
        };
        let fill = if idx == 4 {
            val / range
        } else {
            1. + val / range
        }
        .clamp(0., 1.);
        let reading = div()
            .font(numeric_font(FontWeight::SEMIBOLD))
            .text_size(px(if compact {
                font::DISPLAY
            } else {
                font::HEADING
            }))
            .text_color(rgb(if idx == 0 || color == t.danger {
                color
            } else {
                t.text
            }))
            .child(value);
        meters = meters.child(
            div()
                .flex_1()
                .min_w_0()
                .px(px(if compact { 7. } else { 14. }))
                .py_2()
                .flex()
                .flex_col()
                .gap_1()
                .text_color(rgb(t.muted))
                .text_size(px(font::CAPTION))
                .when(idx > 0, |d| d.border_l_1().border_color(rgb(t.border)))
                .child(title)
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap_1()
                        .child(reading)
                        .child(unit),
                )
                .child(
                    div()
                        .h(px(3.))
                        .bg(rgb(t.border))
                        .child(div().h_full().w(relative(fill)).bg(rgb(color))),
                ),
        );
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .flex_grow(1.)
        .child(meters)
        .child(
            div()
                .relative()
                .h(px(this.plot_height(195., 158.)))
                .flex_grow(1.)
                .child(
                    canvas(
                        |_, _, _| {},
                        move |b, _, window, cx| {
                            draw(
                                PLOT.bounds(b),
                                &history,
                                max_pts,
                                span as f32,
                                t,
                                window,
                                cx,
                            );
                        },
                    )
                    .size_full(),
                )
                .child(PLOT.reference(
                    this,
                    cx,
                    crate::plugin::plot::graph::handle::Axis::new(
                        "targetLufs",
                        Range::linear(-span, 0.),
                    ),
                    target,
                    format!("{target:.1} LUFS"),
                    1.,
                )),
        )
}

fn draw(
    at: Bounds<Pixels>,
    history: &[(f32, f32)],
    max_pts: usize,
    span: f32,
    t: Theme,
    w: &mut Window,
    cx: &mut App,
) {
    let at_xy = |x, y| at.origin + point(at.size.width * x, at.size.height * y);
    let lines = if at.size.height >= px(240.) { 8 } else { 4 };
    for i in 0..=lines {
        let u = i as f32 / lines as f32;
        let value = -(span * u);
        let label = if i == 0 {
            "0".into()
        } else if value.fract().abs() < 0.01 {
            format!("{value:.0}")
        } else {
            format!("{value:.1}")
        };
        let pos = at_xy(0., u);
        w.paint_quad(fill(
            Bounds::new(pos, size(at.size.width, px(1.))),
            alpha(t.border, 0.58),
        ));
        text(&label, pos - point(px(32.), px(6.)), t.muted, None, w, cx);
    }
    let divisions = if at.size.width < px(480.) { 4 } else { 6 };
    for i in 0..=divisions {
        let u = i as f32 / divisions as f32;
        let pos = at_xy(u, 0.);
        w.paint_quad(fill(
            Bounds::new(pos, size(px(1.), at.size.height)),
            alpha(t.border, 0.45),
        ));
        let label = if i == divisions {
            "Now".into()
        } else {
            format!("−{:.1} s", (1. - u) * max_pts as f32 / 10.)
        };
        text(
            &label,
            at_xy(u, 1.) + point(px(0.), px(6.)),
            t.muted,
            Some(at),
            w,
            cx,
        );
    }
    w.with_content_mask(Some(ContentMask { bounds: at }), |w| {
        for short in [false, true] {
            for part in segments(history, max_pts, span, short) {
                if !short {
                    area(at, &part, 1., alpha(t.accent, 0.13), w);
                }
                let color = if short { t.secondary } else { t.accent };
                trace(
                    at,
                    part.into_iter(),
                    rgb(color).into(),
                    if short { 2. } else { 1.45 },
                    w,
                );
            }
        }
    });
}

/// The newest reading is at the right edge; every sample corresponds to one completed hop.
fn segments(
    history: &[(f32, f32)],
    max_pts: usize,
    span: f32,
    short: bool,
) -> Vec<Vec<(f32, f32)>> {
    let mut out = Vec::new();
    let mut part = Vec::new();
    for (index, &(m, s)) in history.iter().enumerate() {
        let v = if short { s } else { m };
        if !v.is_finite() {
            if part.len() >= 2 {
                out.push(std::mem::take(&mut part));
            } else {
                part.clear();
            }
            continue;
        }
        let x = 1. - (history.len() - 1 - index) as f32 / max_pts as f32;
        part.push((x, (-v / span).clamp(0., 1.)));
    }
    if part.len() >= 2 {
        out.push(part);
    }
    out
}

#[cfg(test)]
#[path = "../../tests/unit/visualizer/loudness_view.rs"]
mod tests;
