//! One signal-path device. The title is the handle, separate from every parameter.
use super::{layout::Layout, mix, parameters};
use crate::{
    app::preview::{alpha, Preview},
    mixer::{
        inserts::{
            insert::{Surface, Zone},
            slot_controls::{power, probe},
        },
        model::Strip,
    },
    plugin::details::DetailTarget,
    ui::{
        icons::{icon, Icon},
        tokens::{font, radius, size},
    },
};
use gpui::{prelude::*, *};

pub fn view(
    this: &Preview,
    strip: &Strip,
    index: Option<usize>,
    layout: Layout,
    cx: &Context<Preview>,
) -> Div {
    let t = this.theme;
    let effect = index.map(|i| &strip.effects[i]);
    let target = index.map_or_else(
        || DetailTarget::Instrument(strip.id.clone()),
        |i| strip.insert_target(i),
    );
    let active = effect.is_none_or(|e| !e.bypass);
    let tint = if active {
        this.strip_tint(strip)
    } else {
        t.muted
    };
    let name = effect.map_or(&strip.kind, |e| &e.name);
    let key = format!("{}-{index:?}", strip.id);
    let chain = &this.workspace.chain;
    let found = index.is_some() && chain.current == index;
    let replacing = index.is_some() && this.plugin_drop_target(Surface::Chain, &strip.id, index);
    let owner = strip.id.clone();
    let menu_owner = owner.clone();
    let tip: SharedString = format!(
        "{} · {}{}",
        target.label(),
        name,
        if active { "" } else { " · Bypassed" }
    )
    .into();
    let mut title = div()
        .id(SharedString::from(format!("device-title-{key}")))
        .w_full()
        .flex()
        .h(px(32.))
        .px(px(4.))
        .gap(px(3.))
        .flex_shrink_0()
        .items_center()
        .rounded_t(px(radius::MD))
        .bg(alpha(tint, if t.dark { 0.17 } else { 0.13 }))
        .hover(move |s| s.bg(alpha(tint, 0.26)))
        .cursor_pointer()
        .tooltip(move |_, cx| crate::ui::controls::tip(t, tip.clone(), cx));
    if let Some(i) = index {
        let drag_owner = owner.clone();
        let bypass_target = target.clone();
        title = title
            .child(
                power(t, format!("chain-power-{key}"), active, tint, 18.).when(
                    this.document.view.is_some(),
                    |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.set_insert_bypass(&bypass_target, active);
                            cx.stop_propagation();
                            cx.notify();
                        }))
                    },
                ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(font::MICRO))
                    .font(crate::ui::theme::numeric_font(FontWeight::BOLD))
                    .text_color(rgb(t.muted))
                    .child(format!("{:02}", i + 1)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.mixer_focus.focus(window, cx);
                    this.begin_insert_drag(Surface::Chain, &drag_owner, i, event);
                    cx.stop_propagation();
                    cx.notify();
                }),
            );
    } else {
        let source = target.clone();
        title = title
            .child(icon(Icon::Wave, tint))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_plugin(source.clone(), cx);
                cx.stop_propagation();
            }));
    }
    title = title
        .child(
            div()
                .flex_1()
                .min_w_0()
                .whitespace_normal()
                .line_clamp(2)
                .line_height(px(13.))
                .text_size(px(font::SMALL))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if active { t.text } else { t.muted }))
                .child(name.clone()),
        )
        .child(
            t.icon_button(
                format!("chain-menu-{key}"),
                Icon::ChevronDown,
                "Device options",
            )
            .size(px(size::COMPACT))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                this.open_insert_menu(&menu_owner, index, e.position());
                cx.stop_propagation();
                cx.notify();
            })),
        );
    let mut body = div()
        .flex_1()
        .min_h_0()
        .flex()
        .items_center()
        .justify_center();
    if effect.is_some_and(|e| e.visualizer) || (index.is_none() && layout == Layout::Compact) {
        body = body.child(t.overline(if index.is_none() {
            "Instrument"
        } else {
            "Visualizer"
        }));
    } else {
        if layout == Layout::Devices {
            body = body.child(parameters::controls(this, strip, target, cx));
        }
        if let Some(i) = index {
            body = body
                .when(layout == Layout::Devices, |d| {
                    d.child(t.separator().h(px(48.)))
                })
                .child(mix::knob(this, strip, i, layout, cx));
        }
    }
    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .rounded(px(radius::MD))
        .bg(rgb(t.panel))
        .border_1()
        .border_color(rgb(if replacing || found {
            t.accent
        } else {
            t.border_strong
        }))
        .when_some(index, |d, i| {
            d.child(probe(
                this.document.mixer.insert.bounds.clone(),
                (Surface::Chain, strip.id.clone(), Zone::Insert(i)),
            ))
            .when(this.insert_dragging(Surface::Chain, &strip.id, i), |d| {
                d.opacity(0.45)
            })
        })
        .child(title)
        .child(body.when(!active, |d| d.opacity(0.65)))
        .when(replacing, |d| {
            d.child(crate::mixer::plugin_drop::highlight(t))
        })
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                this.mixer_focus.focus(window, cx);
                this.open_insert_menu(&owner, index, e.position);
                cx.stop_propagation();
                cx.notify();
            }),
        )
}
