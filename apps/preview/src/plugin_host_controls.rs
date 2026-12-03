//! Persistent host mix/bypass controls, separate from the plugin parameter namespace.
use crate::plugin_window::PluginWindow;
use crate::ui_tokens::font;
use gpui::{prelude::*, *};

pub fn view(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let t = this.theme;
    let Some(details) = &this.details else {
        return div();
    };
    let Some(mix) = details
        .parameters
        .iter()
        .find(|p| p.host && p.spec.id == "mix")
        .cloned()
    else {
        return div();
    };
    let Some(bypass) = details
        .parameters
        .iter()
        .find(|p| p.host && p.spec.id == "bypass")
        .cloned()
    else {
        return div();
    };
    let target = this.target.clone();
    let target_auto_bypass = this.target.clone();
    let target_auto_mix = this.target.clone();
    let mix_target = this.target.clone();
    let identity = this.identity.clone();
    let mix_identity = this.identity.clone();
    let mix_readout = mix.clone();
    let mix_auto = mix.clone();
    let bypass_readout = bypass.clone();
    let bypass_auto = bypass.clone();
    let (enabled, can_auto_bypass, can_auto_mix) =
        this.owner.upgrade().map_or((false, false, false), |owner| {
            let owner = owner.read(cx);
            let ready = owner.document_ready();
            (
                ready && owner.plugin_configuration_target(&this.target).is_some(),
                ready
                    && owner
                        .parameter_automation_operation(&this.target, &bypass)
                        .is_some(),
                ready
                    && owner
                        .parameter_automation_operation(&this.target, &mix)
                        .is_some(),
            )
        });
    let bypass_automated = !bypass.automation.is_empty();
    let mix_automated = !mix.automation.is_empty();
    div()
        .h(px(40.))
        .flex_shrink_0()
        .px_3()
        .flex()
        .items_center()
        .gap_3()
        .border_b_1()
        .border_color(rgb(t.border))
        .child(crate::plugin_control_input::record(
            t.ghost(
                "host-bypass",
                if bypass.value >= 0.5 {
                    "Bypassed"
                } else {
                    "Enabled"
                },
            )
            .when(bypass_automated, |d| d.border_1().border_color(rgb(t.gold)))
            .text_color(rgb(if bypass_automated {
                t.gold
            } else if bypass.value >= 0.5 {
                t.muted
            } else {
                t.accent
            }))
            .when(!enabled, |d| d.cursor_default())
            .on_click(cx.listener(move |this, _, window, cx| {
                if !enabled {
                    return;
                }
                this.focus(window);
                let _ = this.owner.update(cx, |owner, cx| {
                    owner.set_plugin_parameter(
                        &target,
                        &identity,
                        &bypass,
                        if bypass.value >= 0.5 { 0. } else { 1. },
                    );
                    cx.notify();
                });
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, window, cx| {
                    if !can_auto_bypass {
                        return;
                    }
                    this.focus(window);
                    let _ = this.owner.update(cx, |owner, cx| {
                        owner.automate_plugin_parameter(&target_auto_bypass, &bypass_auto);
                        cx.notify();
                    });
                    cx.stop_propagation();
                }),
            ),
            &bypass_readout,
            this,
        ))
        .child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child("Mix"),
        )
        .child(
            div()
                .text_size(px(font::BODY))
                .w(px(42.))
                .when(mix_automated, |d| d.text_color(rgb(t.gold)))
                .child(format!("{:.0}%", mix.value * 100.)),
        )
        .child(
            crate::plugin_control_input::record(
                div()
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .when(enabled, |d| d.cursor(CursorStyle::ResizeLeftRight))
                    .child(
                        div()
                            .h(px(4.))
                            .w_full()
                            .rounded_full()
                            .bg(rgb(t.border))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(mix.fraction()))
                                    .rounded_full()
                                    .bg(rgb(if mix_automated { t.gold } else { t.accent })),
                            ),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _, window, cx| {
                            if !can_auto_mix {
                                return;
                            }
                            this.focus(window);
                            let _ = this.owner.update(cx, |owner, cx| {
                                owner.automate_plugin_parameter(&target_auto_mix, &mix_auto);
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            if !enabled {
                                return;
                            }
                            this.focus(window);
                            let _ = this.owner.update(cx, |owner, cx| {
                                if event.click_count == 2 {
                                    owner.set_plugin_parameter(
                                        &mix_target,
                                        &mix_identity,
                                        &mix,
                                        1.,
                                    );
                                } else {
                                    owner.begin_plugin_parameter(
                                        &mix_target,
                                        &mix_identity,
                                        &mix,
                                        event,
                                        true,
                                    );
                                }
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }),
                    ),
                &mix_readout,
                this,
            )
            .flex_1(),
        )
}
