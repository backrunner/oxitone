//! The picker and browser drag-and-drop use the same resource key and hit area.
use crate::plugin::panel::window::PluginWindow;
use gpui::{prelude::*, *};

pub(super) fn target(
    body: Div,
    key: &str,
    this: &PluginWindow,
    cx: &mut Context<PluginWindow>,
) -> Stateful<Div> {
    let t = this.panel_theme();
    let bounds = this.sample_slots.clone();
    let canvas_key = key.to_owned();
    let click_key = key.to_owned();
    let open = this.resource_picker.as_deref() == Some(key);
    body.id(SharedString::from(format!("sample-slot-{key}")))
        .relative()
        .rounded(px(2.))
        .cursor_pointer()
        .bg(rgb(if open { t.raised } else { t.inset }))
        .border_1()
        .border_color(rgb(if open { t.accent } else { t.border }))
        .text_color(rgb(if open { t.text } else { t.muted }))
        .hover(|s| s.border_color(rgb(t.accent)))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.resource_picker = if this.resource_picker.as_ref() == Some(&click_key) {
                None
            } else {
                Some(click_key.clone())
            };
            cx.notify();
        }))
        .child(
            canvas(
                move |area, _, _| {
                    bounds.borrow_mut().insert(canvas_key.clone(), area);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
}
