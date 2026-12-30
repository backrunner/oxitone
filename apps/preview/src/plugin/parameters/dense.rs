//! Compact controls for large plug-in descriptors without a supplied panel.
//! The numeric ID remains visible when a vendor repeats the same display label.
use super::PluginWindow;
use crate::{
    plugin::{controls::input, details::ParameterDetail, layout::model::Control, panel},
    ui::{controls::tip, theme::numeric_font, tokens::font},
};
use gpui::{prelude::*, *};
use oxitone_core::wire::ParameterUnit;

pub(super) fn actions(
    this: &PluginWindow,
    cx: &mut Context<PluginWindow>,
) -> Option<Stateful<Div>> {
    let actions = panel::view::actions(this, cx)?;
    Some(
        div()
            .id("plugin-instance-actions")
            .w_full()
            .flex_shrink_0()
            .max_h(px((this.height * 0.42).max(52.)))
            .border_b_1()
            .border_color(rgb(this.theme.border))
            .overflow_y_scroll()
            .child(actions),
    )
}

pub(super) fn columns(width: f32) -> usize {
    ((width - 8.) / 290.).floor().clamp(1., 4.) as usize
}

pub(super) fn height(this: &PluginWindow) -> f32 {
    if this.details.as_ref().is_some_and(|d| {
        d.info
            .descriptor
            .parameters
            .iter()
            .any(|p| p.unit == ParameterUnit::Enum)
    }) {
        110.
    } else {
        52.
    }
}

pub(super) fn cell(
    this: &PluginWindow,
    p: &ParameterDetail,
    columns: usize,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.theme;
    let id = &p.spec.id;
    let control = if p.spec.unit != ParameterUnit::Enum {
        Control::Fader {
            parameter: id.clone(),
            label: None,
        }
    } else if p.spec.min == 0. && p.spec.max == 1. {
        Control::Toggle {
            parameter: id.clone(),
            label: None,
        }
    } else {
        Control::Readout {
            parameter: id.clone(),
            label: None,
        }
    };
    let description = format!("{} · {id}", p.spec.label);
    div()
        .flex()
        .items_center()
        .w(relative(1. / columns as f32))
        .px_2()
        .child(
            div()
                .id(SharedString::from(format!("source-id-{id}")))
                .w(px(46.))
                .flex_shrink_0()
                .truncate()
                .font(numeric_font(FontWeight::MEDIUM))
                .text_size(px(font::CAPTION))
                .text_color(rgb(if p.explicit { t.accent } else { t.muted }))
                .child(id.clone())
                .tooltip(move |_, cx| tip(t, description.clone(), cx)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(input::view(&control, p, this, cx)),
        )
        .when(this.arming_rows(), |d| {
            d.child(crate::plugin::controls::vst3_arming::inline(this, p, cx))
        })
}
