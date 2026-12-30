//! Scrollable mixer bank, pinned master, routing sidebar and selected strip's device chain.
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
    let destinations = crate::mixer::routing::destinations::Destinations::new(this, selected);
    let chain = &this.workspace.chain;
    let layout = crate::mixer::chain::layout::Layout::for_mixer(height, chain.preferred);
    let chain_height = if chain.open { layout.height() } else { 0. };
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
    // Share the measured height so a wrapped source never staggers the FX rows.
    let single = crate::mixer::inserts::rack_plan::SOURCE;
    let source_height = strips
        .iter()
        .filter(|s| s.instrument)
        .map(|s| this.slot_height(&s.kind, single, cx))
        .fold(single, f32::max);
    let geometry = super::geometry::Geometry::fit(
        height - crate::ui::tokens::size::PANEL_HEADER - 10. - chain_height,
        source_height,
        this.document.view.is_some(),
        strips.iter().map(|s| (s.effects.len(), s.sends().count())),
    );
    let mut bank = div()
        .flex()
        .h(px(geometry.height))
        .w(px((strips.len() - 1) as f32 * STRIP_WIDTH));
    for strip in strips.iter().filter(|s| s.id != "mix_master") {
        bank = bank.child(crate::mixer::strip::view(
            this,
            strip,
            selected.relation(&strip.id),
            geometry,
            destinations.as_ref(),
            cx,
        ));
    }
    if spare >= 280. && this.workspace.mixer_flow_open {
        bank = bank
            .w(px((strips.len() - 1) as f32 * STRIP_WIDTH + spare))
            .child(crate::mixer::flow::view(this, selected, spare, cx));
    } else if strips.len() == 1 && spare >= 168. && this.document.view.is_some() {
        let ready = this.document_ready();
        bank = bank.w(px(spare)).child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(crate::ui::sketch::draw(
                    theme,
                    crate::ui::sketch::Sketch::Faders,
                ))
                .child(theme.label("Mix instruments and effects"))
                .child(
                    theme
                        .button("first-channel", "+ Channel")
                        .when(!ready, |d| d.opacity(0.45))
                        .when(ready, |d| {
                            d.on_click(cx.listener(|this, _, _, cx| {
                                this.create_channel();
                                cx.notify();
                            }))
                        }),
                ),
        );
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
                        .h(px(geometry.height))
                        .child(crate::mixer::strip::view(
                            this,
                            master,
                            selected.relation(&master.id),
                            geometry,
                            destinations.as_ref(),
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
                        .child(bank.id("mixer-bank").min_w_full().min_h_full().on_scroll(
                            cx.listener(|this, event: &ScrollEvent, _, cx| {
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
                                        (old.y + delta.y).clamp(-scroll.max_offset().y, px(0.)),
                                    )
                                } else {
                                    point(
                                        (old.x + movement).clamp(-scroll.max_offset().x, px(0.)),
                                        old.y,
                                    )
                                });
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )),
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
        .w(px(width))
        .max_w(px(width))
        .overflow_hidden()
        .track_focus(&this.mixer_focus)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| this.mixer_focus.focus(window, cx)),
        )
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if this.workspace.chain.focused(window, cx) {
                return;
            }
            if (event.keystroke.modifiers.platform || event.keystroke.modifiers.control)
                && event.keystroke.key == "f"
                && this.workspace.chain.open
            {
                if let Some(input) = &this.workspace.chain.input {
                    input.update(cx, |state, cx| {
                        state.focus(window, cx);
                        state.select_all(window, cx);
                    });
                    cx.stop_propagation();
                }
                return;
            }
            if !event.keystroke.modifiers.platform
                && !event.keystroke.modifiers.control
                && !event.keystroke.modifiers.alt
                && this.mixer_key(&event.keystroke.key)
            {
                cx.stop_propagation();
                cx.notify();
            }
        }))
        .flex_shrink_0()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .bg(rgb(theme.bg))
        .child(
            crate::mixer::header::view(this, selected, width, cx)
                .w_full()
                .min_w_0(),
        )
        .child(body)
        .when(chain.open, |d| {
            d.child(crate::mixer::chain::panel::view(
                this, selected, width, layout, height, cx,
            ))
        })
}
