//! GPUI canvas rendering for the stereo point cloud and meters.
use super::{vectorscope::VectorscopeState, vectorscope_trace::Display, Params};
use crate::app::preview::alpha;
use crate::plugin::panel::window::PluginWindow;
use crate::ui::tokens::font;
use gpui::{prelude::*, *};

pub fn view(state: Option<&VectorscopeState>, p: &Params<'_>, this: &PluginWindow) -> Div {
    let t = this.screen_theme();
    let display = Display::new(p, t.accent, this.width, this.height);
    let image = state.map(|s| s.texture.frame(s, display));
    let meters = state.and_then(VectorscopeState::meters);
    let correlation = meters.as_ref().and_then(|m| m.correlation);
    let corr = correlation.unwrap_or_default();
    let width_pct = meters.as_ref().map_or(0., |m| m.width_pct);
    let balance_db = meters.as_ref().map_or(0., |m| m.balance_db);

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
                            size(side, side),
                        );
                        super::goniometer::guides(at, bounds, display.mode, t, window, cx);
                        if let Some(image) = image {
                            if let Err(e) =
                                window.paint_image(at, at, Corners::default(), image, 0, false)
                            {
                                eprintln!("Could not draw vectorscope: {e}");
                            }
                        }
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
                    correlation,
                    if corr < 0. { t.danger } else { t.accent },
                    t,
                ))
                .child(metric(
                    "Stereo width",
                    false,
                    ["0", "50", "100%"],
                    format!("{width_pct:.0}%"),
                    meters.as_ref().map(|m| m.width_pct * 0.01),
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
                    meters.as_ref().map(|m| m.balance_db / 24.),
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
