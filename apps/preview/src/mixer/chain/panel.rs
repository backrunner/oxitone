//! Chain panel for the selected strip in signal order: a SOURCE card with the instrument,
//! then an INSERTS card of numbered effects ending in an add row. Rows share one grid.
use crate::{
    app::preview::Preview,
    mixer::inserts::slot_controls::label,
    mixer::model::Strip,
    ui::icons::{icon, Icon},
};
use gpui::{prelude::*, *};

pub fn view(this: &Preview, strip: &Strip, width: f32, cx: &Context<Preview>) -> Div {
    let t = this.theme;
    let editable = this.document.view.is_some();
    let mut panel = div().p(px(10.)).flex().flex_col();
    if strip.instrument {
        panel = panel
            .child(label(t, "SOURCE", None, 18.))
            .child(card(t).child(crate::mixer::chain::row::source(this, strip, cx)))
            .child(div().h(px(14.)));
    }
    let mut inserts = card(t);
    for index in 0..strip.effects.len() {
        inserts = inserts.child(crate::mixer::chain::row::insert(
            this,
            strip,
            index,
            width >= 250.,
            cx,
        ));
    }
    if editable {
        inserts = inserts.child(add(this, strip, cx));
    } else if strip.effects.is_empty() {
        inserts = inserts.child(
            crate::mixer::chain::row::row("chain-empty".into(), true, t)
                .text_size(px(10.5))
                .text_color(rgb(t.muted))
                .child("No effects · the signal goes straight to the fader"),
        );
    }
    panel = panel
        .child(label(t, "INSERTS", Some(strip.effects.len()), 18.))
        .child(inserts);
    if editable && !strip.effects.is_empty() {
        panel = panel.child(
            div()
                .pt(px(8.))
                .px(px(2.))
                .text_size(px(9.5))
                .text_color(rgb(t.muted))
                .child("Drag to reorder · Right-click a slot or knob for more"),
        );
    }
    panel
}

fn card(t: crate::ui::theme::Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(t.border))
        .bg(rgb(t.panel))
        .overflow_hidden()
}

/// Last INSERTS row: the add command placed on the name column of the shared grid.
fn add(this: &Preview, strip: &Strip, cx: &Context<Preview>) -> Stateful<Div> {
    let t = this.theme;
    let slot = strip.add_slot();
    crate::mixer::chain::row::row("chain-add-effect".into(), strip.effects.is_empty(), t)
        .rounded_b(px(5.))
        .text_color(rgb(t.muted))
        .opacity(if this.document_ready() { 1. } else { 0.45 })
        .hover(move |s| s.bg(rgb(t.button_hover)).text_color(rgb(t.text)))
        .child(
            div()
                .w(px(18. + 6. + 14.))
                .flex_shrink_0()
                .flex()
                .justify_center()
                .child(icon(Icon::Plus, t.muted)),
        )
        .child("Add effect")
        .on_click(cx.listener(move |this, _, window, cx| {
            this.choose_plugin(slot.clone(), window, cx);
            cx.notify();
        }))
}
