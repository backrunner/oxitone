//! Scrollable mixer bank, pinned master and a separate insert/routing inspector.
use crate::{
    app::preview::{alpha, Preview},
    mixer::model::STRIP_WIDTH,
    workspace::state::Axis,
};
use gpui::{prelude::*, *};

pub fn view(
    this: &Preview,
    height: f32,
    width: f32,
    cx: &mut Context<Preview>,
) -> impl IntoElement {
    let theme = this.theme;
    let strips = this.ordered_strips();
    let master = *strips.iter().find(|s| s.id == "mix_master").unwrap();
    let selected = strips
        .iter()
        .copied()
        .find(|s| s.id == this.selected_scope)
        .unwrap_or(master);
    let strip_height = (height - 54.).max(356.);
    let inspector_width = this
        .workspace
        .inspector_width
        .clamp(190., (width - 150.).max(190.));
    let spare = width
        - strips.len() as f32 * STRIP_WIDTH
        - 11.
        - if this.workspace.inspector_open {
            inspector_width
        } else {
            0.
        };
    let mut bank = div()
        .flex()
        .h(px(strip_height))
        .w(px((strips.len() - 1) as f32 * STRIP_WIDTH));
    for strip in strips.iter().filter(|s| s.id != "mix_master") {
        bank = bank.child(crate::mixer::strip::view(
            this,
            strip,
            selected.relation(&strip.id),
            strip_height,
            cx,
        ));
    }
    if spare >= 280. && this.workspace.mixer_flow_open {
        bank = bank
            .w(px((strips.len() - 1) as f32 * STRIP_WIDTH + spare))
            .child(crate::mixer::flow::view(this, selected, spare, cx));
    }
    let mut body = div()
        .flex_1()
        .min_h_0()
        .flex()
        .overflow_hidden()
        .child(
            div()
                .relative()
                .w(px(STRIP_WIDTH + 1.))
                .h_full()
                .flex_shrink_0()
                .pb(px(10.))
                .border_r_1()
                .border_color(alpha(theme.gold, 0.4))
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .top(this.workspace.mixer.offset().y)
                        .h(px(strip_height))
                        .child(crate::mixer::strip::view(
                            this,
                            master,
                            selected.relation(&master.id),
                            strip_height,
                            cx,
                        )),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id("mixer-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_scroll()
                        .track_scroll(&this.workspace.mixer)
                        // Intercept in the content before the native parent scroll handler.
                        .child(
                            bank.id("mixer-bank")
                                .min_w_full()
                                .min_h_full()
                                .on_scroll_wheel(cx.listener(
                                    |this, event: &ScrollWheelEvent, _, cx| {
                                        let delta = event.delta.pixel_delta(px(28.));
                                        let scroll = &this.workspace.mixer;
                                        let movement = if delta.x.abs() > px(0.) {
                                            delta.x
                                        } else {
                                            delta.y
                                        };
                                        let old = scroll.offset();
                                        scroll.set_offset(if event.modifiers.alt {
                                            point(
                                                old.x,
                                                (old.y + delta.y)
                                                    .clamp(-scroll.max_offset().height, px(0.)),
                                            )
                                        } else {
                                            point(
                                                (old.x + movement)
                                                    .clamp(-scroll.max_offset().width, px(0.)),
                                                old.y,
                                            )
                                        });
                                        cx.stop_propagation();
                                        cx.notify();
                                    },
                                )),
                        ),
                )
                .child(crate::ui::scrollbar::view(
                    "mixer-scrollbar",
                    Axis::Horizontal,
                    &this.workspace.mixer,
                    this,
                    cx,
                )),
        )
        .child(crate::ui::scrollbar::view(
            "mixer-vertical",
            Axis::Vertical,
            &this.workspace.mixer,
            this,
            cx,
        ));
    if this.workspace.inspector_open {
        body = body
            .child(crate::workspace::resize::divider(
                "mixer-inspector-divider",
                Axis::Horizontal,
                crate::workspace::resize::Resize::Inspector {
                    width: inspector_width,
                    max: width - 150.,
                },
                this,
                cx,
            ))
            .child(crate::mixer::inspector::view(
                this,
                selected,
                inspector_width,
                cx,
            ));
    }
    div()
        .id("mixer-panel")
        .track_focus(&this.mixer_focus)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, _| this.mixer_focus.focus(window)),
        )
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
            if !event.keystroke.modifiers.platform
                && !event.keystroke.modifiers.control
                && !event.keystroke.modifiers.alt
                && this.mixer_key(&event.keystroke.key)
            {
                cx.stop_propagation();
                cx.notify();
            }
        }))
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .bg(rgb(theme.bg))
        .child(crate::mixer::header::view(this, selected, width, cx))
        .child(body)
}
