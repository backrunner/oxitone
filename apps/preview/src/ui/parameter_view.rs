//! Fixed-height rows for the virtualized parameter inspector. Unabridged
//! names, technical IDs and automation references remain available on hover.
use crate::{
    plugin::details::ParameterDetail,
    ui::{
        controls::tip,
        parameter_format::number,
        theme::{numeric_font, Theme},
        tokens::font,
    },
};
use gpui::{prelude::*, *};
use oxitone_core::wire::ParameterSmoothing;

#[derive(Clone, Copy, PartialEq)]
pub enum Layout {
    Value,
    Stacked,
    Columns,
}

impl Layout {
    pub fn new(specs: bool, width: f32) -> Self {
        match (specs, width >= 720.) {
            (false, _) => Self::Value,
            (_, true) => Self::Columns,
            _ => Self::Stacked,
        }
    }

    pub fn height(self) -> f32 {
        match self {
            Self::Value => 38.,
            Self::Stacked => 74.,
            Self::Columns => 56.,
        }
    }
}

pub fn row(p: &ParameterDetail, t: Theme, layout: Layout) -> impl IntoElement {
    let spec = &p.spec;
    let scope = if p.host { "host" } else { "plugin" };
    let key = format!("{scope}.{}", spec.id);
    let generated = spec.id.parse::<u32>().is_ok();
    let settings = format!(
        "{} to {} · Default {}",
        number(spec.min),
        number(spec.max),
        number(spec.default)
    );
    let mut behavior = format!(
        "{:?} · {:?} rate · {}",
        spec.mapping
            .unwrap_or(oxitone_core::wire::ParameterMapping::Linear),
        spec.rate,
        match spec.smoothing {
            ParameterSmoothing::None => "No smoothing",
            ParameterSmoothing::Linear => "Linear smoothing",
            ParameterSmoothing::OnePole => "One-pole smoothing",
        }
    );
    if !p.automation.is_empty() {
        behavior.push_str(" · ");
        behavior.push_str(&p.automation.join(", "));
    }
    let summary = format!(
        "{} · {key} · {}\n{settings}\n{behavior}",
        spec.label,
        p.display_value()
    );
    let wide = layout == Layout::Columns;
    let line = |s: String| {
        div()
            .truncate()
            .text_size(px(font::CAPTION))
            .line_height(px(14.))
            .text_color(rgb(t.muted))
            .child(s)
    };
    let column = || div().flex_1().min_w_0().flex().flex_col().gap_1();
    let header = div()
        .flex()
        .items_center()
        .gap_2()
        .when(generated && !wide, |d| {
            d.child(
                line(spec.id.clone())
                    .w(px(38.))
                    .font(numeric_font(FontWeight::MEDIUM)),
            )
        })
        .child(
            column()
                .child(
                    div()
                        .truncate()
                        .text_size(px(font::BODY))
                        .child(spec.label.clone()),
                )
                .when(wide, |d| d.child(line(key.clone()))),
        )
        .when(wide, |d| {
            d.child(
                column()
                    .child(line(settings.clone()).text_color(rgb(t.text)))
                    .child(line(behavior.clone())),
            )
        })
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap_1()
                .when(wide, |d| d.w(px(80.)).justify_end())
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child(if p.explicit { "Source" } else { "Default" })
                .when(!p.automation.is_empty(), |d| {
                    d.child(div().text_color(rgb(t.gold)).child("Auto"))
                }),
        )
        .child(
            div()
                .min_w(px(70.))
                .text_right()
                .truncate()
                .text_size(px(font::BODY))
                .font(numeric_font(FontWeight::SEMIBOLD))
                .text_color(rgb(t.accent))
                .child(p.display_value()),
        );
    div()
        .id(SharedString::from(format!("parameter-{key}")))
        .flex()
        .flex_col()
        .w_full()
        .gap_1()
        .child(header)
        .when(layout == Layout::Stacked, |d| {
            d.child(line(format!("{key} · {settings}")))
                .child(line(behavior))
        })
        .tooltip(move |_, cx| tip(t, summary.clone(), cx))
}
