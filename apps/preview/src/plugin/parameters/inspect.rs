//! Only rows in the viewport get bindings for parameter automation.
use super::PluginWindow;
use crate::{plugin::details::ParameterDetail, ui::parameter_view::Layout};
use gpui::{prelude::*, *};

pub(super) fn height(this: &PluginWindow) -> f32 {
    Layout::new(this.parameter_specs, this.width).height()
}

pub(super) fn row(this: &PluginWindow, p: &ParameterDetail, cx: &Context<PluginWindow>) -> Div {
    let theme = this.theme;
    let owner_entity = this.owner.upgrade();
    let p_auto = p.clone();
    let target_auto = this.target.clone();
    let can_automate = owner_entity.as_ref().is_some_and(|owner| {
        let owner = owner.read(cx);
        owner.document_ready()
            && owner
                .parameter_automation_operation(&this.target, p)
                .is_some()
    });
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(crate::ui::parameter_view::row(
                    p,
                    theme,
                    Layout::new(this.parameter_specs, this.width),
                )),
        )
        .when(!can_automate && this.width >= 720., |d| {
            d.child(div().w(px(56.)))
        })
        .when(can_automate, |d| {
            let p_btn = p_auto.clone();
            let target_btn = target_auto.clone();
            d.child(
                theme
                    .ghost(
                        format!(
                            "automate-param-{}-{}",
                            if p.host { "h" } else { "p" },
                            p.spec.id
                        ),
                        if p.automation.is_empty() {
                            "+ Auto"
                        } else {
                            "+ Clip"
                        },
                    )
                    .w(px(56.))
                    .px_1()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus(window, cx);
                        let _ = this.owner.update(cx, |owner, cx| {
                            owner.automate_plugin_parameter(&target_btn, &p_btn);
                            cx.notify();
                        });
                    })),
            )
        })
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, window, cx| {
                if !can_automate {
                    return;
                }
                this.focus(window, cx);
                let _ = this.owner.update(cx, |owner, cx| {
                    owner.automate_plugin_parameter(&target_auto, &p_auto);
                    cx.notify();
                });
                cx.stop_propagation();
            }),
        )
}
