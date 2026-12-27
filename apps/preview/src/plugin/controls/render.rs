use crate::ui::tokens::{font, radius};
use crate::{plugin::details::ParameterDetail, plugin::layout::model::Control, ui::theme::Theme};
use gpui::{prelude::*, *};
use oxitone_core::wire::ParameterUnit;

pub(crate) const CELL_INSET: f32 = 1.;
pub(crate) const VALUE_INSET: f32 = 3.;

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
            .text_size(px(font::SMALL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(theme.muted))
            .child(label.to_owned()),
    );
    let mut text = value(parameter);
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
        Control::Choice { options, .. } => {
            text = options
                .iter()
                .find(|o| o.value == parameter.value)
                .map_or_else(|| value(parameter), |o| o.label.clone());
            root = root.child(
                div()
                    .h(body)
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .px_2()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(theme.button))
                            .text_size(px(font::SMALL))
                            .child(text.clone()),
                    ),
            );
            text = String::new();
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
            .py(px(2.))
            .text_size(px(font::SMALL))
            .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
            .text_color(rgb(if parameter.automation.is_empty() {
                theme.text
            } else {
                theme.gold
            }))
            .child(text),
    )
}

pub fn value(parameter: &ParameterDetail) -> String {
    let v = parameter.value;
    if parameter.spec.id == "targetLufs" {
        return format!("{v:.1} LUFS");
    }
    if parameter.spec.id == "tiltDb" {
        return format!("{v:+.1} dB/oct");
    }
    if parameter.spec.id.ends_with("Ms") {
        return format!("{v:.1} ms");
    }
    if parameter.spec.id == "rootKey" {
        return crate::piano::layout::note_name(v as u8);
    }
    if matches!(parameter.spec.id.as_str(), "ratio" | "downwardRatio") {
        return format!("{v:.1}:1");
    }
    if parameter.spec.id == "time" {
        return format!("{v:.2}×");
    }
    if parameter.spec.unit == ParameterUnit::Normalized && parameter.spec.id.ends_with(".q") {
        return format!("{v:.2}");
    }
    match parameter.spec.unit {
        ParameterUnit::Beats if v == 1. => "1 beat".into(),
        ParameterUnit::Db => format!("{v:.1} dB"),
        ParameterUnit::Hz if v >= 1000. => format!("{:.2} kHz", v / 1000.),
        ParameterUnit::Hz if v < 10. => format!("{v:.2} Hz"),
        ParameterUnit::Hz => format!("{v:.0} Hz"),
        ParameterUnit::Seconds if v < 1. => format!("{:.1} ms", v * 1000.),
        ParameterUnit::Seconds => format!("{v:.2} s"),
        ParameterUnit::Semitones => format!("{} st", crate::ui::parameter_format::number(v)),
        ParameterUnit::Normalized if parameter.spec.min == 0. && parameter.spec.max == 1. => {
            format!("{:.0}%", v * 100.)
        }
        ParameterUnit::Normalized | ParameterUnit::Enum => crate::ui::parameter_format::number(v),
        _ => format!(
            "{} {}",
            crate::ui::parameter_format::number(v),
            crate::ui::parameter_format::unit(parameter.spec.unit)
        ),
    }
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
        .px_2()
        .flex()
        .flex_col()
        .justify_center()
        .gap_2()
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(font::CAPTION))
                .child(div().text_color(rgb(t.muted)).child(label.to_owned()))
                .child(
                    div()
                        .text_color(rgb(if parameter.automation.is_empty() {
                            t.text
                        } else {
                            t.gold
                        }))
                        .child(value(parameter)),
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
                        .ml(px(-3.))
                        .top(px(-3.))
                        .w(px(6.))
                        .h(px(10.))
                        .rounded(px(radius::XS))
                        .bg(rgb(t.text)),
                ),
        )
}
