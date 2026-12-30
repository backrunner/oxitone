//! Compact device controls use the same instance-specific descriptor, parameter
//! projection and edit gestures as the full plugin panel.
use super::layout::Layout;
use crate::plugin::controls::parameter_drag::Drag;
use crate::{
    app::preview::Preview,
    mixer::model::Strip,
    plugin::details::{self, DetailTarget, ParameterDetail},
    ui::{
        theme::Theme,
        tokens::{font, radius},
    },
};
use gpui::{prelude::*, *};
use oxitone_core::wire::{ParameterMapping, ParameterUnit};

pub fn controls(this: &Preview, strip: &Strip, target: DetailTarget, cx: &Context<Preview>) -> Div {
    let project = this.project.as_ref().unwrap();
    let effect = target.slot().map(|i| &strip.effects[i]);
    let cache = effect.map_or(&strip.source_controls, |e| &e.controls);
    let controls = cache.get_or_init(|| {
        let Some(details) = details::resolve(project, &target) else {
            return Vec::new();
        };
        let builtin = details.info.descriptor.plugin_id.starts_with("oxitone.");
        let delay = details.info.descriptor.plugin_id == "oxitone.delay";
        let free = details
            .parameters
            .iter()
            .any(|p| p.spec.id == "timeSeconds" && p.explicit)
            && !details
                .parameters
                .iter()
                .any(|p| p.spec.id == "timeBeats" && p.explicit);
        let mut candidates: Vec<_> = details
            .parameters
            .into_iter()
            .filter(|p| {
                !p.host
                    && p.spec.unit != ParameterUnit::Enum
                    && p.spec.mapping != Some(ParameterMapping::Enum)
                    && p.spec.min < p.spec.max
                    && (effect.is_none() || p.spec.id != "mix")
                    && !(delay && p.spec.id == if free { "timeBeats" } else { "timeSeconds" })
            })
            .enumerate()
            .collect();
        // Pick authored settings first, then restore descriptor order so editing a
        // default knob doesn't move it under the pointer when its value is accepted.
        candidates.sort_by_key(|(_, p)| !p.explicit);
        candidates.truncate(if effect.is_some() { 2 } else { 3 });
        candidates.sort_by_key(|(index, _)| *index);
        let mut parameters: Vec<_> = candidates.into_iter().map(|(_, p)| p).collect();
        if builtin {
            for parameter in &mut parameters {
                let spec = &mut parameter.spec;
                spec.label = spec
                    .label
                    .split(" (")
                    .next()
                    .unwrap_or(&spec.label)
                    .replace("Frequency", "Freq")
                    .replace("Band ", "B")
                    .replace("Osc A ", "A ")
                    .replace("Osc B ", "B ");
            }
        }
        parameters
    });
    let identity = crate::plugin::identity::key(project, &target);
    let enabled = this.document_ready() && this.plugin_configuration_target(&target).is_some();
    let t = this.theme;
    let muted = effect.is_some_and(|e| e.bypass);
    let mut row = div()
        .flex()
        .items_center()
        .justify_around()
        .flex_1()
        .min_w_0();
    for control in controls {
        let mut parameter = control.clone();
        if let Some(change) = this
            .document
            .plugin
            .changes()
            .iter()
            .find(|c| !c.host && c.identity == identity && c.parameter == parameter.spec.id)
        {
            parameter.value = change.value;
        }
        let color = if !parameter.automation.is_empty() {
            t.gold
        } else if muted {
            t.muted
        } else {
            this.strip_tint(strip)
        };
        let tip: SharedString =
            format!("{} · {}", parameter.spec.label, parameter.display_value()).into();
        let target = target.clone();
        let identity = identity.clone();
        let id = format!("chain-{identity}-{}", parameter.spec.id);
        row = row.child(
            dial(t, &parameter, color, Layout::Devices)
                .id(SharedString::from(id))
                .tooltip(move |_, cx| crate::ui::controls::tip(t, tip.clone(), cx))
                .when(enabled, |d| {
                    d.cursor(CursorStyle::ResizeUpDown)
                        .hover(move |s| s.bg(rgb(t.button_hover)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                this.mixer_focus.focus(window, cx);
                                if event.click_count == 2 {
                                    this.set_plugin_parameter(
                                        &target,
                                        &identity,
                                        &parameter,
                                        parameter.spec.default,
                                    );
                                } else {
                                    this.begin_plugin_parameter(
                                        &target,
                                        &identity,
                                        &parameter,
                                        event,
                                        Drag::Dial,
                                    );
                                }
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                }),
        );
    }
    row
}

pub fn dial(t: Theme, p: &ParameterDetail, color: u32, layout: Layout) -> Div {
    let compact = layout == Layout::Compact;
    let label = if p.host { "Dry/Wet" } else { &p.spec.label };
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(radius::SM))
        .gap(px(3.))
        .when(!compact, |d| d.flex_col().w(px(60.)).h(px(68.)))
        .when(compact, |d| d.px(px(5.)).h(px(29.)))
        .child(
            div()
                .truncate()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .when(!compact, |d| d.w_full().text_center())
                .child(label.to_owned()),
        )
        .child(crate::mixer::knob::knob(
            p.fraction(),
            p.spec.mapping == Some(ParameterMapping::Bipolar),
            rgb(color),
            t,
            if compact { 21. } else { 30. },
        ))
        .child(
            div()
                .truncate()
                .text_size(px(font::CAPTION))
                .when(!compact, |d| d.w_full().text_center())
                .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
                .text_color(rgb(if color == t.gold { t.gold } else { t.text }))
                .child(if p.host {
                    format!("{:.0}%", p.value * 100.)
                } else if p.spec.unit == ParameterUnit::Beats {
                    format!("{:.2} beats", p.value)
                } else {
                    p.display_value()
                }),
        )
}
