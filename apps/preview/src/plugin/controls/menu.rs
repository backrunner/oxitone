//! Flat option menu for built-in selectors. It floats outside the scroll
//! container so opening it never pushes the parameter being edited off screen.
use crate::{
    plugin::{details::ParameterDetail, layout::model::Choice, panel::window::PluginWindow},
    ui::icons::{icon, Icon},
};
use gpui::{prelude::*, *};

pub(super) fn view(
    options: &[Choice],
    parameter: &ParameterDetail,
    this: &PluginWindow,
    enabled: bool,
    cx: &mut Context<PluginWindow>,
) -> impl IntoElement {
    let t = this.panel_theme();
    let mut menu = t
        .surface()
        .id("parameter-options")
        .occlude()
        .w(px(204.))
        .max_h(px(276.))
        .p_1()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
            this.choice_open = None;
            cx.stop_propagation();
            cx.notify();
        }));
    for option in options {
        let target = this.target.clone();
        let identity = this.identity.clone();
        let p = parameter.clone();
        let value = option.value;
        let active = value == p.value;
        let key = format!("choice:{}:{value}", p.spec.id);
        let bounds = this.parameter_bounds.clone();
        let entry = t
            .ghost(key.clone(), option.label.clone())
            .relative()
            .flex_shrink_0()
            .justify_between()
            .h(px(29.))
            .when(active, |d| d.child(icon(Icon::Check, t.accent)))
            .when(!enabled, |d| d.cursor_default())
            .child(
                canvas(
                    move |area, _, _| {
                        bounds.borrow_mut().insert(key.clone(), area);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus(window, cx);
                this.choice_open = None;
                if enabled && !active {
                    let _ = this.owner.update(cx, |owner, cx| {
                        owner.set_plugin_parameter(&target, &identity, &p, value);
                        cx.notify();
                    });
                }
                cx.notify();
                cx.stop_propagation();
            }));
        menu = menu.child(entry);
    }
    deferred(
        anchored()
            .position(this.choice_origin)
            .snap_to_window_with_margin(px(8.))
            .child(menu),
    )
    .with_priority(1)
}
