//! Keep the canvas, continuous readout and gestures in the same coordinate space.
use crate::{
    plugin::panel::window::PluginWindow,
    ui::{theme::numeric_font, tokens::font},
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy)]
pub(super) struct PlotArea {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl PlotArea {
    pub fn bounds(self, b: Bounds<Pixels>) -> Bounds<Pixels> {
        Bounds::new(
            b.origin + point(px(self.left), px(self.top)),
            size(
                (b.size.width - px(self.left + self.right)).max(px(1.)),
                (b.size.height - px(self.top + self.bottom)).max(px(1.)),
            ),
        )
    }

    pub fn overlay(self) -> Div {
        div()
            .absolute()
            .left(px(self.left))
            .right(px(self.right))
            .top(px(self.top))
            .bottom(px(self.bottom))
    }

    pub fn interactive(
        self,
        id: &'static str,
        height: f32,
        this: &PluginWindow,
        cx: &Context<PluginWindow>,
        paint: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let cell = this.visualizer_bounds.clone();
        div()
            .id(id)
            .relative()
            .w_full()
            .h(px(height))
            .flex_grow(1.)
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                let at = self.bounds(this.visualizer_bounds.get());
                let next = at.contains(&event.position).then(|| {
                    let pos = event.position - at.origin;
                    (
                        (pos.x / at.size.width).clamp(0., 1.),
                        (pos.y / at.size.height).clamp(0., 1.),
                    )
                });
                if this.visualizer_hover != next {
                    this.visualizer_hover = next;
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !*hovered && this.visualizer_hover.take().is_some() {
                    cx.notify();
                }
            }))
            .child(
                canvas(
                    move |b, _, _| cell.set(b),
                    move |b, _, w, cx| paint(self.bounds(b), w, cx),
                )
                .size_full(),
            )
    }
}

pub fn readings(t: crate::ui::theme::Theme) -> Div {
    div()
        .px_3()
        .pt_2()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(font::CAPTION))
        .font(numeric_font(FontWeight::MEDIUM))
        .text_color(rgb(t.muted))
}

pub fn key(label: &'static str, color: u32) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .child(div().w(px(13.)).h(px(2.)).bg(rgb(color)))
        .child(label)
}
