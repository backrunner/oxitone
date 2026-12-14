//! A horizontal device lane attached to the Mixer, independent of the routing sidebar.
use super::{
    device,
    layout::{Layout, EDGE, GAP},
    state, toolbar,
};
use crate::{
    app::preview::Preview,
    mixer::{
        inserts::{
            insert::{Surface, Zone},
            slot_controls::probe,
        },
        model::Strip,
    },
    workspace::state::Axis,
};
use gpui::{prelude::*, *};

pub fn view(
    this: &Preview,
    strip: &Strip,
    width: f32,
    layout: Layout,
    height: f32,
    cx: &mut Context<Preview>,
) -> Div {
    let t = this.theme;
    let chain = &this.workspace.chain;
    let scroll = &chain.scroll;
    let source = usize::from(strip.instrument);
    let count = source + strip.effects.len();
    let previous = chain.layout.replace(layout);
    let offset = -f32::from(scroll.offset().x);
    let x = if let Some(i) = chain.reveal.take() {
        layout.left(source + i) - EDGE
    } else if layout != previous {
        offset * layout.stride() / previous.stride()
    } else {
        offset
    };
    let left = x.clamp(0., (layout.width(count) - width).max(0.));
    scroll.set_offset(point(px(-left), px(0.)));
    let mut lane = div()
        .id("chain-devices")
        .relative()
        .w(px(layout.width(count).max(width)))
        .h_full()
        .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
            let delta = event.delta.pixel_delta(px(36.));
            let movement = if delta.x.abs() > delta.y.abs() {
                delta.x
            } else {
                delta.y
            };
            state::scroll(&this.workspace.chain.scroll, -f32::from(movement));
            cx.stop_propagation();
            cx.notify();
        }));
    for pos in layout.visible(count, left, width) {
        let index = pos.checked_sub(source);
        let x = layout.left(pos);
        lane = lane.child(
            div()
                .absolute()
                .left(px(x))
                .top(px(EDGE))
                .bottom(px(2.))
                .w(px(layout.stride() - GAP))
                .child(device::view(this, strip, index, layout, cx)),
        );
        if pos > 0 {
            lane = lane.child(
                div()
                    .absolute()
                    .left(px(x - GAP))
                    .w(px(GAP))
                    .top(relative(0.5))
                    .h(px(2.))
                    .bg(rgb(t.border_strong)),
            );
        }
    }
    if count == 0 {
        lane = lane.child(t.empty_state(
            "No effects",
            if this.document.view.is_some() {
                "Add an effect or drop one here"
            } else {
                "Signal goes straight to the fader"
            },
        ));
    }
    if let Some(drag) =
        this.document.mixer.insert.drag.as_ref().filter(|d| {
            d.surface == Surface::Chain && d.owner == strip.id && d.destination().is_some()
        })
    {
        let x = layout.left(source + drag.gap.unwrap()) - GAP / 2.;
        lane = lane.child(
            div()
                .absolute()
                .left(px(x - 1.))
                .top(px(4.))
                .bottom_0()
                .w(px(2.))
                .bg(rgb(t.accent)),
        );
    }
    let target = this.plugin_drop_target(Surface::Chain, &strip.id, None);
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .h(px(layout.height()))
        .bg(rgb(t.bg))
        .border_t_1()
        .border_color(rgb(t.border_strong))
        .child(toolbar::view(
            this,
            strip,
            width,
            layout,
            height >= Layout::MIN_FULL_HEIGHT,
            cx,
        ))
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(probe(
                    this.document.mixer.insert.bounds.clone(),
                    (Surface::Chain, strip.id.clone(), Zone::Strip),
                ))
                .child(
                    div()
                        .id("chain-scroll")
                        .size_full()
                        .overflow_x_scroll()
                        .track_scroll(scroll)
                        .child(lane),
                )
                .when(target, |d| d.child(crate::mixer::plugin_drop::highlight(t))),
        )
        .child(crate::ui::scrollbar::view(
            "chain-scrollbar",
            Axis::Horizontal,
            scroll,
            this,
            cx,
        ))
}
