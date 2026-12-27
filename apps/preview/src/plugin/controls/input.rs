//! Interactive wrappers shared by bundled and third-party declarative controls.
use crate::{
    plugin::details::ParameterDetail, plugin::layout::model::Control,
    plugin::panel::window::PluginWindow,
};
use gpui::{prelude::*, *};

pub fn view(
    control: &Control,
    parameter: &ParameterDetail,
    this: &PluginWindow,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let mut theme = this.oscillator_theme(&parameter.spec.id);
    if this.device == crate::plugin::appearance::Device::Tone
        && this.details.as_ref().is_some_and(|d| {
            d.info.library.is_none()
                && matches!(
                    d.info.descriptor.plugin_id.as_str(),
                    "oxitone.eq" | "oxitone.dynamic-eq"
                )
        })
    {
        if let Some(band) = parameter
            .spec
            .id
            .strip_prefix("band")
            .and_then(|s| s.split('.').next())
            .and_then(|s| s.parse::<usize>().ok())
        {
            theme.accent = theme.track(band);
            theme.on_accent = theme.on_color(theme.accent);
        }
    }
    let (enabled, automatable) = this.owner.upgrade().map_or((false, false), |owner| {
        let owner = owner.read(cx);
        let ready = owner.document_ready();
        (
            ready && owner.plugin_configuration_target(&this.target).is_some(),
            ready
                && owner
                    .parameter_automation_operation(&this.target, parameter)
                    .is_some(),
        )
    });
    if let Control::Choice { options, .. } = control {
        return crate::plugin::controls::choice::view(
            control, options, parameter, this, enabled, cx,
        );
    }
    let p = parameter.clone();
    let p_auto = parameter.clone();
    let target = this.target.clone();
    let target_auto = this.target.clone();
    let identity = this.identity.clone();
    let horizontal = matches!(control, Control::Fader { .. });
    let toggle = matches!(control, Control::Toggle { .. });
    let editable = enabled && !matches!(control, Control::Readout { .. });
    let cap = this
        .identity()
        .map_or(crate::plugin::skin::cap::Cap::Halo, |skin| skin.cap);
    let scale = if this.hero() {
        crate::plugin::controls::dial::LARGE
    } else {
        1.
    };
    let root = crate::plugin::controls::render::control_view(control, parameter, theme, cap, scale)
        .when(editable, |d| {
            d.cursor(if toggle {
                CursorStyle::PointingHand
            } else {
                if horizontal {
                    CursorStyle::ResizeLeftRight
                } else {
                    CursorStyle::ResizeUpDown
                }
            })
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                if !editable {
                    return;
                }
                this.focus(window, cx);
                this.choice_open = None;
                let _ = this.owner.update(cx, |owner, cx| {
                    if event.click_count == 2 {
                        owner.set_plugin_parameter(&target, &identity, &p, p.spec.default);
                    } else if toggle {
                        owner.set_plugin_parameter(
                            &target,
                            &identity,
                            &p,
                            if p.value >= 0.5 { 0. } else { 1. },
                        );
                    } else {
                        owner.begin_plugin_parameter(&target, &identity, &p, event, horizontal);
                    }
                    cx.notify();
                });
                cx.stop_propagation();
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, window, cx| {
                if !automatable {
                    return;
                }
                this.focus(window, cx);
                this.choice_open = None;
                let _ = this.owner.update(cx, |owner, cx| {
                    owner.automate_plugin_parameter(&target_auto, &p_auto);
                    cx.notify();
                });
                cx.stop_propagation();
            }),
        );
    record(root, parameter, this)
}

pub fn record(element: impl IntoElement, parameter: &ParameterDetail, this: &PluginWindow) -> Div {
    let bounds = this.parameter_bounds.clone();
    let id = format!(
        "{}:{}",
        if parameter.host { "host" } else { "plugin" },
        parameter.spec.id
    );
    div().relative().child(element).child(
        canvas(
            move |area, _, _| {
                bounds.borrow_mut().insert(id.clone(), area);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full(),
    )
}

/// A horizontal drag on a source display uses the same transaction as a fader.
pub fn horizontal_surface(
    element: Div,
    position: &str,
    this: &PluginWindow,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let Some(p) = this
        .details
        .as_ref()
        .and_then(|d| {
            d.parameters
                .iter()
                .find(|p| !p.host && p.spec.id == position)
        })
        .cloned()
    else {
        return element;
    };
    let enabled = this.owner.upgrade().is_some_and(|owner| {
        owner.read(cx).document_ready()
            && owner
                .read(cx)
                .plugin_configuration_target(&this.target)
                .is_some()
    });
    let target = this.target.clone();
    let identity = this.identity.clone();
    let bounds = this.parameter_bounds.clone();
    let key = format!("surface:{position}");
    element
        .relative()
        .when(enabled, |d| d.cursor(CursorStyle::ResizeLeftRight))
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
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                if !enabled {
                    return;
                }
                this.focus(window, cx);
                this.choice_open = None;
                let _ = this.owner.update(cx, |owner, cx| {
                    if event.click_count == 2 {
                        owner.set_plugin_parameter(&target, &identity, &p, p.spec.default);
                    } else {
                        owner.begin_plugin_parameter(&target, &identity, &p, event, true);
                    }
                    cx.notify();
                });
                cx.stop_propagation();
            }),
        )
}
