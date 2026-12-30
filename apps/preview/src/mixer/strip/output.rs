//! Footer navigation. The destination and the strip's own routing inspector
//! are independent hit targets; neither writes an edit.
use crate::{
    app::preview::{alpha, Preview},
    mixer::model::Strip,
    ui::{
        controls::tip,
        icons::{icon, Icon},
    },
};
use gpui::{prelude::*, *};

pub(super) fn view(
    this: &Preview,
    strip: &Strip,
    related: Option<&'static str>,
    tint: u32,
    cx: &Context<Preview>,
) -> Div {
    let t = this.theme;
    let route = strip.output();
    let destination = route.map(|r| r.destination.clone());
    let label = route.map_or_else(|| "Device".to_owned(), |r| r.destination_name.clone());
    let help = if strip.id == "mix_master" {
        format!("Stereo device output · {} inputs", strip.inputs.len())
    } else {
        format!("Follow output to {label}")
    };
    let active = this.workspace.inspector_open && this.selected_scope == strip.id;
    let sends = strip.sends().count();
    let hint = format!("{} · Routing · {sends} sends", strip.name);
    let id = strip.id.clone();
    let color = if active || sends > 0 {
        t.accent
    } else {
        t.muted
    };
    let jump = div()
        .id(SharedString::from(format!("strip-output-{id}")))
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .px(px(3.))
        .gap(px(2.))
        .rounded(px(3.))
        .text_size(px(10.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(t.muted))
        .child(icon(
            Icon::Output,
            if related.is_some() { tint } else { t.muted },
        ))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .tooltip(move |_, cx| tip(t, help.clone(), cx))
        .when_some(destination, |d, target| {
            d.cursor_pointer()
                .hover(move |s| s.bg(rgb(t.button_hover)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_mixer(&target);
                    cx.stop_propagation();
                    cx.notify();
                }))
        });
    let routes = t
        .ghost(SharedString::from(format!("strip-routing-{id}")), "")
        .w(px(if sends == 0 { 22. } else { 30. }))
        .h_full()
        .px_0()
        .gap(px(1.))
        .when(active, |d| d.bg(alpha(t.accent, 0.14)))
        .child(icon(Icon::Route, color))
        .when(sends > 0, |d| {
            d.child(
                div()
                    .text_color(rgb(color))
                    .text_size(px(9.))
                    .child(sends.to_string()),
            )
        })
        .tooltip(move |_, cx| tip(t, hint.clone(), cx))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_mixer(&id);
            this.workspace.inspector_open = !active;
            this.workspace.route_picker = None;
            cx.stop_propagation();
            cx.notify();
        }));
    div()
        .h(px(super::geometry::OUTPUT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .border_t_1()
        .border_color(rgb(t.border))
        .p(px(2.))
        .gap(px(1.))
        .child(jump)
        .child(routes)
}
