//! Advanced synth controls share a disclosure in both the rack and the one-oscillator view.
use super::window::PluginWindow;
use crate::ui::icons::{icon, Icon};
use gpui::{prelude::*, *};

pub(super) fn control(
    this: &PluginWindow,
    group: &str,
    inline: bool,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.panel_theme();
    let id = group.to_owned();
    let label = if id.starts_with("osc") {
        "Tuning & phase"
    } else if matches!(id.as_str(), "lfo3" | "lfo4") {
        "Point values"
    } else {
        "Curve & timing"
    };
    let expanded = this.expanded_groups.contains(group);
    let glyph = if expanded {
        Icon::ChevronUp
    } else {
        Icon::ChevronDown
    };
    let button = t
        .ghost(format!("details-{id}"), label)
        .w_full()
        .justify_between()
        .h(px(28.))
        .text_color(rgb(t.muted))
        .when(inline, |d| d.bg(rgb(t.bg)).px_2().h(px(32.)))
        .child(icon(glyph, t.muted))
        .on_click(cx.listener(move |this, _, _, cx| {
            if !this.expanded_groups.remove(&id) {
                this.expanded_groups.insert(id.clone());
            }
            cx.notify();
        }));
    if inline {
        div().flex().h_full().items_center().child(button)
    } else {
        div()
            .mt_1()
            .border_t_1()
            .border_color(crate::app::preview::alpha(t.border, 0.5))
            .child(button)
    }
}
