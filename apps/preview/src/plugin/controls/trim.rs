//! A single full-width fader can afford calibration marks in the declared parameter space.
use super::parameter_drag::Range;
use crate::{
    plugin::details::ParameterDetail,
    ui::{
        theme::{numeric_font, Theme},
        tokens::{font, radius},
    },
};
use gpui::{prelude::*, *};

pub(super) const INSET: f32 = 16.;

pub(super) fn view(label: &str, parameter: &ParameterDetail, t: Theme) -> Div {
    let range = Range::parameter(&parameter.spec);
    let default = range.fraction(parameter.spec.default).clamp(0., 1.) as f32;
    let at = parameter.fraction();
    let accent = if parameter.automation.is_empty() {
        t.accent
    } else {
        t.gold
    };
    let origin = if range.min < 0. && range.max > 0. {
        range.fraction(0.) as f32
    } else {
        0.
    };
    // The ruler never takes input. Keep its 41 ticks out of the layout tree.
    let marks = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            for i in 0..=40 {
                let height = px(if i % 10 == 0 {
                    13.
                } else if i % 5 == 0 {
                    8.
                } else {
                    4.
                });
                let x = bounds.left() + bounds.size.width * (i as f32 / 40.);
                let color = if i % 5 == 0 { t.muted } else { t.border };
                window.paint_quad(fill(
                    Bounds::new(point(x, bounds.bottom() - height), size(px(1.), height)),
                    rgb(color),
                ));
            }
        },
    )
    .w_full()
    .h(px(14.));
    let mut values = div()
        .w_full()
        .flex()
        .justify_between()
        .text_size(px(font::SMALL))
        .text_color(rgb(t.muted))
        .font(numeric_font(FontWeight::MEDIUM));
    let mut probe = parameter.clone();
    for x in [0., 0.5, 1.] {
        probe.value = range.value(x);
        values = values.child(div().truncate().child(probe.display_value()));
    }
    let track = div()
        .relative()
        .w_full()
        .h(px(6.))
        .rounded_full()
        .bg(rgb(t.inset))
        .child(
            div()
                .absolute()
                .left(relative(origin.min(at)))
                .w(relative((at - origin).abs()))
                .h_full()
                .bg(rgb(accent))
                .rounded_full(),
        )
        .child(
            div()
                .absolute()
                .left(relative(default))
                .top(px(-6.))
                .w(px(1.))
                .h(px(18.))
                .bg(rgb(t.muted)),
        )
        .child(
            div()
                .absolute()
                .left(relative(at))
                .ml(px(-8.))
                .top(px(-11.))
                .w(px(16.))
                .h(px(28.))
                .rounded(px(radius::SM))
                .border_1()
                .border_color(rgb(t.inset))
                .flex()
                .justify_center()
                .bg(rgb(t.text))
                .child(div().w(px(2.)).h_full().bg(rgb(t.panel))),
        );
    div()
        .w_full()
        .h(px(154.))
        .px(px(INSET))
        .flex()
        .flex_col()
        .justify_center()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .truncate()
                        .text_size(px(font::BODY))
                        .child(label.to_owned()),
                )
                .child(
                    div()
                        .font(numeric_font(FontWeight::SEMIBOLD))
                        .text_color(rgb(accent))
                        .text_size(px(26.))
                        .line_height(px(32.))
                        .child(parameter.display_value()),
                ),
        )
        .child(marks)
        .child(track)
        .child(values)
}
