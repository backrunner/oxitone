//! Persistent host mix/bypass controls, separate from the plugin parameter namespace.
use super::parameter_drag::Drag;
use crate::plugin::panel::window::PluginWindow;
use crate::ui::tokens::font;
use gpui::{prelude::*, *};

pub fn view(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let t = this.panel_theme();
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
    let visualizer = oxitone_mixer::is_visualizer_plugin(&details.info.descriptor.plugin_id);
    let bypass_automated = !bypass.automation.is_empty();
    let mix_automated = !mix.automation.is_empty();
    let compact = this.compact_insert();
    let track_width = if compact {
        (this.width - 330.).clamp(76., 135.)
    } else {
        135.
    };
    let row = div()
        .h(px(34.))
        .flex_shrink_0()
        .px(px(if this.inline_host() { 0. } else { 8. }))
        .flex()
        .items_center()
        .gap(px(if compact { 5. } else { 8. }))
        .when(!this.inline_host(), |row| {
            row.border_b_1().border_color(rgb(t.border))
        })
        .child(crate::plugin::controls::input::record(
            t.ghost("host-bypass", "")
                .gap_2()
                .px_2()
                .child(crate::ui::icons::icon(
                    crate::ui::icons::Icon::Power,
                    if bypass_automated {
                        t.gold
                    } else if bypass.value >= 0.5 {
                        t.muted
                    } else {
                        t.accent
                    },
                ))
                .when((!compact && !visualizer) || bypass.value >= 0.5, |d| {
                    d.text_color(rgb(if bypass_automated {
                        t.gold
                    } else if bypass.value >= 0.5 {
                        t.muted
                    } else {
                        t.text
                    }))
                    .child(if bypass.value >= 0.5 {
                        "Bypassed"
                    } else {
                        "On"
                    })
                })
                .tooltip(move |_, cx| crate::ui::controls::tip(t, "Toggle insert bypass", cx))
                .when(!enabled, |d| d.cursor_default())
                .on_click(cx.listener(move |this, _, window, cx| {
                    if !enabled {
                        return;
                    }
                    this.focus(window, cx);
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
                        this.focus(window, cx);
                        let _ = this.owner.update(cx, |owner, cx| {
                            owner.automate_plugin_parameter(&target_auto_bypass, &bypass_auto);
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }),
                ),
            &bypass_readout,
            this,
        ));
    if visualizer {
        return row.child(crate::visualizer::status(this, cx));
    }
    row.child(t.separator())
        .child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child("Mix"),
        )
        .child(
            div()
                .text_size(px(font::SMALL))
                .w(px(36.))
                .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                .when(mix_automated, |d| d.text_color(rgb(t.gold)))
                .child(format!("{:.0}%", mix.value * 100.)),
        )
        .child(
            crate::plugin::controls::input::record(
                div()
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .when(enabled, |d| d.cursor(CursorStyle::ResizeLeftRight))
                    .child(
                        div()
                            .h(px(3.))
                            .w_full()
                            .rounded_full()
                            .bg(rgb(t.border))
                            .child(
                                div()
                                    .h_full()
                                    .relative()
                                    .w(relative(mix.fraction()))
                                    .child(
                                        div()
                                            .absolute()
                                            .top(px(-4.))
                                            .right(px(-3.))
                                            .w(px(6.))
                                            .h(px(11.))
                                            .rounded(px(1.5))
                                            .bg(rgb(if mix_automated { t.gold } else { t.text })),
                                    )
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
                            this.focus(window, cx);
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
                            this.focus(window, cx);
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
                                        Drag::Fader(track_width),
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
            .w(px(track_width))
            .flex_shrink_0(),
        )
}
