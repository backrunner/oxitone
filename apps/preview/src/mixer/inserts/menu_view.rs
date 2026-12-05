//! Slot menu overlay: grouped commands with disabled states, dismissed by any outside press.
use crate::{
    app::preview::{alpha, Preview},
    mixer::inserts::menu::{actions, Action},
    ui::icons::{icon, Icon},
};
use gpui::{prelude::*, *};

pub fn menu(this: &Preview, cx: &mut Context<Preview>) -> impl IntoElement {
    let t = this.theme;
    let Some(state) = &this.document.mixer.insert.menu else {
        return div().into_any_element();
    };
    let bypassed = this
        .project
        .as_ref()
        .and_then(|p| {
            crate::mixer::model::strips(p)
                .iter()
                .find(|s| s.id == state.owner)
        })
        .and_then(|s| state.index.and_then(|i| s.effects.get(i)))
        .is_some_and(|e| e.bypass);
    let mut list = t
        .surface()
        .id("insert-menu")
        .occlude()
        .w(px(176.))
        .p_1()
        .flex()
        .flex_col()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    for (row, &action) in actions(state.index, state.mix).iter().enumerate() {
        let enabled = this.insert_action_enabled(state, action);
        let danger = action == Action::Remove;
        if row > 0 && action.separated() {
            list = list.child(div().h(px(1.)).my_1().mx_2().bg(rgb(t.border)));
        }
        let tone = if !enabled {
            alpha(t.muted, 0.5)
        } else if danger {
            rgb(t.danger)
        } else {
            rgb(t.text)
        };
        list = list.child(
            div()
                .id(SharedString::from(format!("insert-menu-{action:?}")))
                .h(px(28.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(5.))
                .text_size(px(11.5))
                .text_color(tone)
                .child(icon(
                    action.icon(),
                    if enabled { t.muted } else { t.border },
                ))
                .child(div().flex_1().child(action.label()))
                .when(action == Action::Bypass && bypassed, |d| {
                    d.child(icon(Icon::Check, t.accent))
                })
                .when(enabled, |d| {
                    d.cursor_pointer()
                        .hover(move |s| s.bg(rgb(t.button_hover)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.insert_menu_action(action, window, cx);
                            cx.stop_propagation();
                            cx.notify();
                        }))
                }),
        );
    }
    let close =
        |this: &mut Preview, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Preview>| {
            this.document.mixer.insert.menu = None;
            cx.stop_propagation();
            cx.notify();
        };
    // The shield dismisses without activating strips, faders or notes underneath it.
    deferred(
        div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(close))
            .on_mouse_down(MouseButton::Right, cx.listener(close))
            .child(
                anchored()
                    .anchor(Corner::TopLeft)
                    .position(state.at + point(px(2.), px(2.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(list),
            ),
    )
    .with_priority(1)
    .into_any_element()
}
