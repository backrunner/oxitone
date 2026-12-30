//! Two primary dials flank the mode switches. No empty module or second row
//! just to hold an oversampling selector. Compact layouts keep the normal menu.
use super::window::PluginWindow;
use crate::{
    plugin::{
        controls::{input, switches},
        layout::model::{Control, Group},
    },
    ui::{theme::Theme, tokens::font},
};
use gpui::{prelude::*, *};

pub(super) fn view(
    this: &PluginWindow,
    group: &Group,
    cx: &mut Context<PluginWindow>,
) -> Option<Div> {
    let d = this.details.as_ref()?;
    let id = d.info.descriptor.plugin_id.as_str();
    if !matches!(
        id,
        "oxitone.filter" | "oxitone.saturator" | "oxitone.clipper" | "oxitone.slicer"
    ) {
        return None;
    }
    let t = this.panel_theme();
    let mut dials = Vec::new();
    let mut settings = div().w(px(264.)).flex_shrink_0().flex().flex_col().gap_1();
    for control in &group.controls {
        let p = super::rows::binding(d, control)?;
        match control {
            Control::Knob { .. } => dials.push(input::view(control, p, this, cx)),
            Control::Choice { label, options, .. } if options.len() == 2 => {
                settings = settings.child(switches::view(
                    label.as_deref().unwrap_or(&p.spec.label),
                    options,
                    p,
                    this,
                    cx,
                ));
            }
            Control::Choice { .. } => settings = settings.child(input::view(control, p, this, cx)),
            Control::Readout { parameter, .. } if parameter == "tempoFactor" => {
                settings = settings.child(input::record(sync(this, t), p, this));
            }
            _ => return None,
        }
    }
    let [left, right]: [Div; 2] = dials.try_into().ok()?;
    let dial = |control| div().flex_1().max_w(px(186.)).child(control);
    Some(
        div()
            .w_full()
            .border_t_1()
            .border_color(rgb(t.border))
            .flex()
            .items_center()
            .justify_center()
            .gap_3()
            .py_3()
            .child(dial(left))
            .child(settings)
            .child(dial(right)),
    )
}

/// tempoFactor belongs to the engine. Its default is not a live rate readout.
pub(super) fn sync(this: &PluginWindow, t: Theme) -> Div {
    let repitch = this
        .details
        .as_ref()
        .and_then(|d| d.state.as_ref())
        .and_then(|s| s.get("tempoSync"))
        .and_then(|s| s.as_str())
        == Some("repitch");
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1()
        .text_size(px(font::SMALL))
        .text_color(rgb(t.muted))
        .child("Tempo sync")
        .child(
            div()
                .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                .text_size(px(font::TITLE))
                .text_color(rgb(t.text))
                .child(if repitch { "Repitch" } else { "Off · 1.00×" }),
        )
}
