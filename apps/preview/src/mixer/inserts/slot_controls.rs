//! Slot primitives shared by the strip rack and the Chain panel: hit probes for drag and
//! drop, the insertion line, the power LED and section labels.
use crate::{
    mixer::inserts::insert::{SlotBounds, Surface, Zone},
    ui::theme::Theme,
};
use gpui::{prelude::*, *};

/// Records the visible part of a zone for drag and drop hit testing on its surface.
pub fn probe(bounds: SlotBounds, key: (Surface, String, Zone)) -> impl IntoElement {
    canvas(
        move |area, window, _| {
            let visible = area.intersect(&window.content_mask().bounds);
            bounds.borrow_mut().insert(key.clone(), visible);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// Insertion line over the divider above (or below the last) slot while dragging.
pub fn drop_marker(t: Theme, above: bool) -> Div {
    let line = div()
        .absolute()
        .left(px(-1.))
        .right(px(-1.))
        .h(px(2.))
        .rounded_full()
        .bg(rgb(t.accent));
    if above {
        line.top(px(-1.5))
    } else {
        line.bottom(px(-1.5))
    }
}

/// Power LED in a fixed `width` column: filled while processing, hollow when bypassed.
pub fn power(t: Theme, id: String, active: bool, tint: u32, width: f32) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .hover(move |s| s.bg(rgb(t.button)))
        .child(
            div()
                .size(px(7.))
                .rounded_full()
                .when(active, |d| d.bg(rgb(tint)))
                .when(!active, |d| d.border_1().border_color(rgb(t.muted))),
        )
        // Keep the slot's drag from starting under the LED.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// Uppercase area label with an optional right-aligned count.
pub fn label(t: Theme, text: &'static str, count: Option<usize>, height: f32) -> Div {
    div()
        .h(px(height))
        .flex_shrink_0()
        .px(px(2.))
        .flex()
        .items_end()
        .justify_between()
        .pb(px(3.))
        .text_size(px(8.5))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(t.muted))
        .child(text)
        .when_some(count.filter(|c| *c > 0), |d, count| {
            d.child(count.to_string())
        })
}
