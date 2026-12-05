//! GPUI canvas rendering for polar goniometer, Lissajous scope, and stereo meters.
use super::vectorscope::{VectorscopeState, MAX_CHUNKS};
use super::Params;
use crate::app::preview::alpha;
use crate::plugin::panel::window::PluginWindow;
use crate::ui::tokens::font;
use gpui::{prelude::*, *};

pub fn view(state: Option<&VectorscopeState>, p: &Params<'_>, this: &PluginWindow) -> Div {
    let t = this.theme;
    let mode = p.i("mode", 0);
    let persistence = p.v("persistence", 0.6) as f32;
    let gain_lin = 10.0_f32.powf(p.v("gainDb", 0.0) as f32 / 20.0);
    let keep = (1.0 + persistence * (MAX_CHUNKS - 1) as f32).round() as usize;
    let chunks = state.map(|s| s.tail_chunks(keep)).unwrap_or_default();
    let corr = state.map_or(0.0, |s| s.correlation);
    let width_pct = state.map_or(0.0, |s| s.width_pct);
    let balance_db = state.map_or(0.0, |s| s.balance_db);

    div()
        .w_full()
        .h(px(260.0))
        .flex()
        .gap_3()
        .child(
            div()
                .flex_1()
                .h_full()
                .rounded_md()
                .bg(rgb(t.scope))
                .border_1()
                .border_color(rgb(t.border))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, cx| {
                            let side = bounds.size.width.min(bounds.size.height) - px(24.0);
                            let at = Bounds::new(
                                bounds.origin
                                    + point(
                                        (bounds.size.width - side) * 0.5,
                                        (bounds.size.height - side) * 0.5,
                                    ),
                                size(side.max(px(1.0)), side.max(px(1.0))),
                            );
                            paint_guides(at, mode, t, window, cx);
                            let total = chunks.len().max(1);
                            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                                for (age, chunk) in chunks.iter().enumerate() {
                                    let a = 0.14 + 0.78 * ((age + 1) as f32 / total as f32);
                                    crate::plugin::plot::visuals::trace(
                                        at,
                                        chunk.iter().map(|&[l, r]| {
                                            if mode == 1 {
                                                (
                                                    (0.5 + l * gain_lin * 0.45).clamp(0.0, 1.0),
                                                    (0.5 - r * gain_lin * 0.45).clamp(0.0, 1.0),
                                                )
                                            } else {
                                                let s = (r - l) * gain_lin * 0.34;
                                                let m = (l + r) * gain_lin * 0.34;
                                                (
                                                    (0.5 + s).clamp(0.0, 1.0),
                                                    (0.5 - m).clamp(0.0, 1.0),
                                                )
                                            }
                                        }),
                                        alpha(t.accent, a).into(),
                                        if age + 1 == total { 1.6 } else { 1.1 },
                                        window,
                                    );
                                }
                            });
                        },
                    )
                    .size_full(),
                ),
        )
        .child(
            div()
                .w(px(210.0))
                .h_full()
                .p_3()
                .rounded_md()
                .bg(rgb(t.scope))
                .border_1()
                .border_color(rgb(t.border))
                .flex()
                .flex_col()
                .justify_between()
                .child(metric_bipolar(
                    "Phase Correlation",
                    format!("{corr:+.2}"),
                    corr,
                    if corr < 0.0 { t.danger } else { t.accent },
                    t,
                ))
                .child(metric_unipolar(
                    "Stereo Width",
                    format!("{width_pct:.0}%"),
                    width_pct / 100.0,
                    t.secondary,
                    t,
                ))
                .child(metric_bipolar(
                    "L / R Balance",
                    if balance_db.abs() < 0.1 {
                        "Center".into()
                    } else if balance_db < 0.0 {
                        format!("L {:.1} dB", -balance_db)
                    } else {
                        format!("R {:.1} dB", balance_db)
                    },
                    (balance_db / 12.0).clamp(-1.0, 1.0),
                    t.gold,
                    t,
                )),
        )
}

fn metric_bipolar(
    label: &str,
    readout: String,
    val: f32,
    color: u32,
    t: crate::ui::theme::Theme,
) -> Div {
    let clamped = val.clamp(-1.0, 1.0);
    let left = if clamped < 0.0 {
        0.5 + clamped * 0.5
    } else {
        0.5
    };
    let width = (clamped.abs() * 0.5).clamp(0.0, 0.5);
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(font::CAPTION))
                .child(div().text_color(rgb(t.muted)).child(label.to_owned()))
                .child(
                    div()
                        .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                        .text_color(rgb(color))
                        .child(readout),
                ),
        )
        .child(
            div()
                .relative()
                .w_full()
                .h(px(6.0))
                .rounded_full()
                .bg(rgb(t.border))
                .child(
                    div()
                        .absolute()
                        .left(relative(left))
                        .w(relative(width))
                        .h_full()
                        .rounded_full()
                        .bg(rgb(color)),
                )
                .child(
                    div()
                        .absolute()
                        .left(relative(0.5))
                        .w(px(1.0))
                        .h_full()
                        .bg(rgb(t.text)),
                ),
        )
}

fn metric_unipolar(
    label: &str,
    readout: String,
    frac: f32,
    color: u32,
    t: crate::ui::theme::Theme,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(font::CAPTION))
                .child(div().text_color(rgb(t.muted)).child(label.to_owned()))
                .child(
                    div()
                        .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                        .text_color(rgb(t.text))
                        .child(readout),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(6.0))
                .rounded_full()
                .bg(rgb(t.border))
                .child(
                    div()
                        .h_full()
                        .w(relative(frac.clamp(0.0, 1.0)))
                        .rounded_full()
                        .bg(rgb(color)),
                ),
        )
}

fn paint_guides(
    at: Bounds<Pixels>,
    mode: i32,
    t: crate::ui::theme::Theme,
    window: &mut Window,
    cx: &mut App,
) {
    window.paint_quad(fill(
        Bounds::new(
            at.origin + point(at.size.width * 0.5, px(0.0)),
            size(px(1.0), at.size.height),
        ),
        alpha(t.border, 0.7),
    ));
    window.paint_quad(fill(
        Bounds::new(
            at.origin + point(px(0.0), at.size.height * 0.5),
            size(at.size.width, px(1.0)),
        ),
        alpha(t.border, 0.7),
    ));
    crate::plugin::plot::visuals::trace(
        at,
        [(0.15, 0.15), (0.85, 0.85)].into_iter(),
        alpha(t.border, 0.45).into(),
        1.0,
        window,
    );
    crate::plugin::plot::visuals::trace(
        at,
        [(0.85, 0.15), (0.15, 0.85)].into_iter(),
        alpha(t.border, 0.45).into(),
        1.0,
        window,
    );
    let labels: [(&str, f32, f32); 4] = if mode == 1 {
        [
            ("R+", 0.51, 0.02),
            ("R−", 0.51, 0.90),
            ("L−", 0.02, 0.52),
            ("L+", 0.90, 0.52),
        ]
    } else {
        [
            ("M", 0.51, 0.02),
            ("−S", 0.02, 0.52),
            ("+S", 0.88, 0.52),
            ("L / R", 0.14, 0.10),
        ]
    };
    for (text, x, y) in labels {
        crate::plugin::plot::graph::paint::text(
            text,
            at.origin + point(at.size.width * x, at.size.height * y),
            t.muted,
            None,
            window,
            cx,
        );
    }
}
