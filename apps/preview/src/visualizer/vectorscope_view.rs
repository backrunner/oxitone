//! GPUI canvas rendering for polar goniometer, Lissajous scope, and stereo meters.
use super::vectorscope::{VectorscopeState, MAX_CHUNKS};
use super::Params;
use crate::app::preview::alpha;
use crate::plugin::panel::window::PluginWindow;
use crate::ui::tokens::font;
use gpui::{prelude::*, *};

pub fn view(state: Option<&VectorscopeState>, p: &Params<'_>, this: &PluginWindow) -> Div {
    let t = this.screen_theme();
    let xy = p.i("mode", 0) == 1;
    let signal = state.is_some_and(|s| s.signal);
    let persistence = p.v("persistence", 0.6) as f32;
    let gain_lin = 10.0_f32.powf(p.v("gainDb", 0.0) as f32 / 20.0);
    let keep = (1.0 + persistence * (MAX_CHUNKS - 1) as f32).round() as usize;
    let chunks = state.map(|s| s.tail_chunks(keep)).unwrap_or_default();
    let corr = state.map_or(0.0, |s| s.correlation);
    let width_pct = state.map_or(0.0, |s| s.width_pct);
    let balance_db = state.map_or(0.0, |s| s.balance_db);

    div()
        .w_full()
        .h(px(this.plot_height(260., 208.)))
        .flex_grow(1.)
        .flex()
        .items_stretch()
        .child(
            div().flex_1().min_w_0().child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        let side =
                            (bounds.size.width.min(bounds.size.height) - px(48.)).max(px(1.));
                        let at = Bounds::new(
                            bounds.origin
                                + point(
                                    (bounds.size.width - side) * 0.5,
                                    (bounds.size.height - side) * 0.5,
                                ),
                            size(side.max(px(1.0)), side.max(px(1.0))),
                        );
                        super::goniometer::guides(at, bounds, xy, t, window, cx);
                        let total = chunks.len().max(1);
                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            for (age, chunk) in chunks.iter().enumerate() {
                                let a = 0.06 + 0.78 * ((age + 1) as f32 / total as f32).powi(2);
                                crate::plugin::plot::visuals::trace(
                                    at,
                                    chunk
                                        .iter()
                                        .map(|&s| super::goniometer::project(s, gain_lin, xy)),
                                    alpha(t.accent, a).into(),
                                    if age + 1 == total { 1.35 } else { 0.9 },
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
                .w(px(if this.width < 600. { 164. } else { 222. }))
                .px_3()
                .border_l_1()
                .border_color(rgb(t.border))
                .flex()
                .flex_col()
                .justify_around()
                .child(metric(
                    "Correlation",
                    true,
                    ["−1", "0", "+1"],
                    format!("{corr:+.2}"),
                    signal.then_some(corr),
                    if corr < 0. { t.danger } else { t.accent },
                    t,
                ))
                .child(metric(
                    "Stereo width",
                    false,
                    ["0", "50", "100%"],
                    format!("{width_pct:.0}%"),
                    signal.then_some(width_pct * 0.01),
                    t.secondary,
                    t,
                ))
                .child(metric(
                    "Balance",
                    true,
                    ["L 24", "0", "24 R"],
                    if balance_db.abs() < 0.05 {
                        "Center".into()
                    } else if balance_db < 0. {
                        format!("L {:.1} dB", -balance_db)
                    } else {
                        format!("R {balance_db:.1} dB")
                    },
                    signal.then_some(balance_db / 24.),
                    t.gold,
                    t,
                )),
        )
}

fn metric(
    name: &'static str,
    bipolar: bool,
    scale: [&'static str; 3],
    value: String,
    amount: Option<f32>,
    color: u32,
    t: crate::ui::theme::Theme,
) -> Div {
    let start = if bipolar { 0.5 } else { 0. };
    let mark = amount
        .map(|a| if bipolar { 0.5 + a * 0.5 } else { a })
        .unwrap_or(start)
        .clamp(0., 1.);
    let left = start.min(mark);
    let span = (mark - start).abs();
    let mut bar = div().relative().h(px(8.)).bg(rgb(t.border)).child(
        div()
            .absolute()
            .left(relative(left))
            .w(relative(span))
            .h_full()
            .bg(alpha(color, 0.70)),
    );
    for i in 1..16 {
        bar = bar.child(
            div()
                .absolute()
                .left(relative(i as f32 / 16.))
                .h_full()
                .w(px(1.))
                .bg(if bipolar && i == 8 {
                    rgb(t.muted)
                } else {
                    alpha(t.scope, 0.8)
                }),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap_1()
        .w_full()
        .text_size(px(font::CAPTION))
        .text_color(rgb(t.muted))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(name)
                .child(
                    div()
                        .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                        .text_size(px(font::BODY))
                        .text_color(rgb(if amount.is_some() { t.text } else { t.muted }))
                        .child(if amount.is_some() {
                            value
                        } else {
                            "—".into()
                        }),
                ),
        )
        .child(bar.when(amount.is_some(), |bar| {
            bar.child(
                div()
                    .absolute()
                    .left(relative(mark))
                    .ml(px(-1.))
                    .top(px(-2.))
                    .h(px(12.))
                    .w(px(2.))
                    .bg(rgb(color)),
            )
        }))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(font::MICRO))
                .children(scale),
        )
}
