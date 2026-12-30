use crate::ui::tokens::{font, radius};
use crate::{plugin::details::ParameterDetail, plugin::layout::model::Control, ui::theme::Theme};
use gpui::{prelude::*, *};

pub(super) const FADER_INSET: f32 = 8.;
pub(crate) const CELL_INSET: f32 = 1.;
pub(crate) const VALUE_INSET: f32 = 3.;

/// Label and value rows stay fixed while the value changes digit count.
pub(crate) fn control_size(large: bool) -> f32 {
    if large {
        font::BODY
    } else {
        font::SMALL
    }
}

pub fn control_view(
    control: &Control,
    parameter: &ParameterDetail,
    theme: Theme,
    cap: crate::plugin::skin::cap::Cap,
    scale: f32,
) -> Div {
    let label = control.label().unwrap_or(&parameter.spec.label);
    if matches!(control, Control::Fader { .. }) {
        return fader(label, parameter, theme);
    }
    let body = px(58. * scale);
    let size = px(control_size(scale > 1.));
    let mut root = div()
        .h(px(44.) + body)
        .px(px(CELL_INSET))
        .flex()
        .flex_col()
        .items_center()
        .rounded(px(radius::SM))
        .hover(move |style| style.bg(crate::app::preview::alpha(theme.text, 0.04)));
    root = root.child(
        div()
            .w_full()
            .truncate()
            .text_center()
            .h(px(21.))
            .line_height(px(19.))
            .text_size(size)
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(theme.muted))
            .child(label.to_owned()),
    );
    let mut text = parameter.display_value();
    match control {
        Control::Knob { .. } => {
            root = root.child(crate::plugin::controls::dial::dial(
                parameter, theme, cap, scale,
            ))
        }
        Control::Toggle { .. } => {
            text = if parameter.value >= 0.5 { "On" } else { "Off" }.into();
            root = root.child(
                div().h(body).flex().items_center().child(
                    div()
                        .w(px(38.))
                        .h(px(18.))
                        .p(px(3.))
                        .flex()
                        .rounded_full()
                        .bg(rgb(if parameter.value >= 0.5 {
                            theme.accent
                        } else {
                            theme.border_strong
                        }))
                        .when(parameter.value >= 0.5, |d| d.justify_end())
                        .child(div().size(px(12.)).rounded_full().bg(rgb(
                            if parameter.value >= 0.5 {
                                theme.on_accent
                            } else {
                                theme.muted
                            },
                        ))),
                ),
            );
        }
        _ => {
            root = root.child(
                div()
                    .h(body)
                    .flex()
                    .items_center()
                    .text_size(px(font::HEADING))
                    .child(text.clone()),
            );
            text = String::new();
        }
    }
    root.child(
        div()
            .when(text.is_empty(), |d| d.opacity(0.))
            .px(px(VALUE_INSET))
            .whitespace_nowrap()
            .min_w(px(46.))
            .text_center()
            .h(px(23.))
            .line_height(px(19.))
            .text_size(size)
            .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
            .text_color(rgb(if parameter.automation.is_empty() {
                theme.text
            } else {
                theme.gold
            }))
            .child(text),
    )
}

fn fader(label: &str, parameter: &ParameterDetail, t: Theme) -> Div {
    let neutral = if parameter.spec.min < 0. && parameter.spec.max > 0. {
        (-parameter.spec.min / (parameter.spec.max - parameter.spec.min)) as f32
    } else {
        0.
    };
    let fraction = parameter.fraction();
    div()
        .w_full()
        .h(px(42.))
        .px(px(FADER_INSET))
        .flex()
        .flex_col()
        .justify_center()
        .gap_2()
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(font::SMALL))
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(t.muted))
                        .child(label.to_owned()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_color(rgb(if parameter.automation.is_empty() {
                            t.text
                        } else {
                            t.gold
                        }))
                        .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
                        .child(parameter.display_value()),
                ),
        )
        .child(
            div()
                .relative()
                .w_full()
                .h(px(4.))
                .rounded_full()
                .bg(rgb(t.border))
                .child(
                    div()
                        .absolute()
                        .left(relative(neutral.min(fraction)))
                        .h_full()
                        .w(relative((fraction - neutral).abs()))
                        .rounded_full()
                        .bg(rgb(t.accent)),
                )
                .child(
                    div()
                        .absolute()
                        .left(relative(parameter.fraction()))
                        .ml(px(-3.5))
                        .top(px(-4.))
                        .w(px(7.))
                        .h(px(12.))
                        .rounded(px(radius::XS))
                        .bg(rgb(t.text)),
                ),
        )
}
