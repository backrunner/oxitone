//! Insert wet/dry knob. Vertical drag is one host configuration transaction (Shift for fine
//! steps), double click resets to 100%, and right click offers reset and automation.
use crate::{
    app::preview::Preview, mixer::chain::row::CONTROL, mixer::inserts::menu::Action,
    mixer::model::Strip, workspace::windows::manager::WindowId,
};
use gpui::{prelude::*, *};

pub fn knob(
    this: &Preview,
    strip: &Strip,
    index: usize,
    wide: bool,
    cx: &Context<Preview>,
) -> Stateful<Div> {
    let t = this.theme;
    let effect = &strip.effects[index];
    let value = this.insert_mix_value(strip, index);
    let parameter = strip.insert_mix(index);
    let target = strip.insert_target(index);
    let identity = effect.instance.clone();
    let enabled = this.document_ready() && identity.is_some();
    let automated = !effect.mix_lanes.is_empty();
    let color = if automated {
        t.gold
    } else if effect.bypass {
        t.muted
    } else {
        this.strip_tint(strip)
    };
    let readout = format!("{:.0}%", value * 100.);
    let tip: SharedString = if automated {
        format!("Wet/dry {readout} · Automated").into()
    } else {
        format!("Wet/dry {readout}").into()
    };
    let owner = strip.id.clone();
    let (bounds, key) = (
        this.document.mixer.bounds.clone(),
        format!("{}-mix-{index}", strip.id),
    );
    div()
        .id(SharedString::from(format!(
            "chain-mix-{}-{index}",
            strip.id
        )))
        .relative()
        .w(px(if wide { CONTROL } else { 28. }))
        .h(px(30.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(5.))
        .px(px(2.))
        .rounded(px(5.))
        .when(enabled, |d| {
            d.cursor(CursorStyle::ResizeUpDown)
                .hover(move |s| s.bg(rgb(t.button)))
        })
        .when(wide, |d| {
            d.child(
                div()
                    .text_size(px(10.))
                    .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
                    .text_color(rgb(if automated { t.gold } else { t.muted }))
                    .child(readout),
            )
        })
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
        .child(crate::mixer::knob::knob(
            value as f32,
            false,
            rgb(color),
            t,
            24.,
        ))
        .tooltip(move |_, cx| crate::ui::controls::tip(t, tip.clone(), cx))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                let Some(identity) = identity.as_ref().filter(|_| enabled) else {
                    return;
                };
                window.focus(&this.workspace_focus, cx);
                if event.click_count == 2 {
                    this.set_plugin_parameter(&target, identity, &parameter, 1.);
                } else {
                    this.begin_plugin_parameter(&target, identity, &parameter, event, false);
                }
                cx.notify();
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.open_mix_menu(&owner, index, event.position);
                cx.stop_propagation();
                cx.notify();
            }),
        )
}

impl Preview {
    pub fn mix_action_enabled(&self, strip: &Strip, index: usize, action: Action) -> bool {
        let effect = &strip.effects[index];
        let ready = self.document_ready() && effect.instance.is_some();
        match action {
            Action::ResetMix => ready && (effect.mix - 1.).abs() > 1e-9,
            Action::Automate => ready && self.mix_automation_operation(strip, index).is_some(),
            Action::EditAutomation => !effect.mix_lanes.is_empty(),
            _ => false,
        }
    }
    pub fn mix_action(
        &mut self,
        owner: &str,
        index: usize,
        action: Action,
        window: &mut Window,
        cx: &mut gpui::App,
    ) {
        let Some(strip) = self.project.as_ref().and_then(|p| {
            crate::mixer::model::strips(p)
                .iter()
                .find(|s| s.id == owner)
        }) else {
            return;
        };
        let (target, parameter) = (strip.insert_target(index), strip.insert_mix(index));
        let identity = strip.effects[index].instance.clone();
        let lanes = strip.effects[index].mix_lanes.clone();
        let lane = lanes.first().cloned();
        let operation = self.mix_automation_operation(strip, index);
        if action == Action::Automate && operation.is_some() {
            self.reveal_mix_automation(identity.clone(), lanes);
        }
        match action {
            Action::ResetMix => {
                if let Some(identity) = identity {
                    self.set_plugin_parameter(&target, &identity, &parameter, 1.);
                }
            }
            Action::Automate => {
                if let Some(operation) = operation {
                    self.document_request(operation);
                }
            }
            Action::EditAutomation => {
                self.document.automation.selected = lane;
                self.document.automation.open = true;
                self.document.windows.focus(WindowId::Automation);
                window.focus(&self.workspace_focus, cx);
            }
            _ => {}
        }
    }
}
