//! Wavetable's signal path fits two rows on a full console. Compact layouts
//! keep the same groups, bindings and disclosure state, one group at a time.
use super::{groups, window::PluginWindow};
use crate::plugin::layout::model::Page;
use gpui::{prelude::*, *};

pub(super) fn view(
    this: &PluginWindow,
    page: &Page,
    width: f32,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let banks = &page.groups;
    if this.sections().is_some() {
        return groups::view(this, banks, width, cx);
    }
    let rack = div().w_full().flex().flex_col();
    match page.id.as_str() {
        "shaping" => rack
            .child(groups::view(this, &banks[..3], width, cx))
            .child(groups::view(this, &banks[3..], width, cx)),
        "modulation" => {
            let lane = |i: usize, cx: &mut Context<PluginWindow>| {
                div()
                    .flex_1()
                    .min_w_0()
                    .when(i == 4, |d| {
                        d.border_l_1().border_color(rgb(this.panel_theme().border))
                    })
                    .child(groups::view(this, &banks[i..=i], width / 3., cx))
            };
            let row = div()
                .flex()
                .w_full()
                .child(lane(3, cx))
                .child(lane(4, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .border_l_1()
                        .border_color(rgb(this.panel_theme().border))
                        .child(groups::view(this, &banks[5..6], width / 3., cx))
                        .child(groups::view(this, &banks[6..], width / 3., cx)),
                );
            rack.child(groups::view(this, &banks[..3], width, cx))
                .child(row)
        }
        "matrix" => crate::plugin::controls::routing::view(this, banks, width, cx),
        _ => groups::view(this, banks, width, cx),
    }
}
