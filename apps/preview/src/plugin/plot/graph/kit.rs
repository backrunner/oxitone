//! Six role gains, sharing the parameter gesture path with the detailed controls.
use super::handle::{Axis, Handle};
use crate::{
    app::preview::alpha,
    plugin::{controls::parameter_drag::Range, panel::window::PluginWindow},
    ui::{theme::numeric_font, tokens::font},
};
use gpui::{prelude::*, *};

pub(crate) const ROLES: [(&str, &str); 6] = [
    ("Kick", "kick.level"),
    ("Snare", "snare.level"),
    ("Hat", "hat.level"),
    ("Tom", "tom.level"),
    ("Cym", "cymbal.level"),
    ("Perc", "perc.level"),
];

pub(crate) fn view(this: &PluginWindow, enabled: bool, cx: &mut Context<PluginWindow>) -> Div {
    let t = this.screen_theme();
    let mut row = div()
        .flex()
        .flex_shrink_0()
        .border_t_1()
        .border_color(rgb(t.border))
        .h(px(if this.small_panel() { 80. } else { 112. }))
        .py_1()
        .px_2();
    let Some(details) = &this.details else {
        return row;
    };
    for (label, id) in ROLES {
        let Some(p) = details
            .parameters
            .iter()
            .find(|p| !p.host && p.spec.id == id)
        else {
            continue;
        };
        let h = p.fraction();
        let color = if p.automation.is_empty() {
            t.accent
        } else {
            t.gold
        };
        let handle = Handle {
            position: (0.5, 1. - h),
            label: label.into(),
            x: None,
            y: Some(Axis::new(id, Range::parameter(&p.spec))),
            auxiliary: None,
            color: 0,
        };
        let key = handle.key();
        let measured = this.parameter_bounds.clone();
        let meter = div()
            .relative()
            .w(px(8.))
            .flex_1()
            .bg(rgb(t.border))
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .w_full()
                    .h(relative(h))
                    .bg(alpha(color, 0.74)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(-4.))
                    .top(relative(0.5))
                    .h(px(1.))
                    .w(px(16.))
                    .bg(alpha(t.muted, 0.85)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(-4.))
                    .top(relative(1. - h))
                    .mt(px(-2.))
                    .h(px(4.))
                    .w(px(16.))
                    .bg(rgb(t.text)),
            )
            .child(
                canvas(
                    move |at, _, _| {
                        measured.borrow_mut().insert(key.clone(), at);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            );
        row = row.child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .gap_1()
                .items_center()
                .text_size(px(font::CAPTION))
                .child(div().text_color(rgb(t.muted)).child(label))
                .child(meter)
                .child(
                    div()
                        .font(numeric_font(FontWeight::MEDIUM))
                        .child(format!("{:.2}×", p.value)),
                )
                .when(enabled, |d| {
                    d.cursor(CursorStyle::ResizeUpDown)
                        .hover(move |s| s.bg(alpha(t.text, 0.04)))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e, window, cx| {
                        if !enabled {
                            return;
                        }
                        let area = this.parameter_bounds.borrow().get(&handle.key()).copied();
                        if let Some(area) = area {
                            super::handle::begin(this, &handle, area, e, window, cx);
                            cx.stop_propagation();
                        }
                    }),
                ),
        );
    }
    row
}
