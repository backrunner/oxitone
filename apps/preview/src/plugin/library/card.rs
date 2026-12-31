//! Device cards. Each shows its badge and purpose, so a plugin can be found by eye.
use crate::{
    app::preview::{alpha, Preview},
    plugin::{
        library::manager::CatalogEntry,
        skin::{
            identity::{identity, Identity},
            mark::mark,
            palette::legible,
        },
    },
    ui::tokens::{font, radius},
    workspace::windows::manager::WindowId,
};
use gpui::{prelude::*, *};

const HEIGHT: f32 = 62.;
/// Narrower cards would cut most taglines.
const WIDTH: f32 = 230.;

pub(crate) fn columns(width: f32) -> usize {
    ((width - 16.) / WIDTH).floor().clamp(1., 5.) as usize
}

impl CatalogEntry {
    pub(crate) fn identity(&self) -> Option<Identity> {
        (self.device() != crate::plugin::appearance::Device::External)
            .then(|| identity(&self.plugin_id))
            .flatten()
    }
}

impl Preview {
    pub(crate) fn library_columns(&self) -> usize {
        columns(self.document.windows.bounds(WindowId::Plugins).width)
    }
}

pub fn list(this: &Preview, entries: &[&CatalogEntry], cx: &mut Context<Preview>) -> Stateful<Div> {
    let t = this.theme;
    let mut names = std::collections::HashMap::new();
    for entry in entries {
        *names.entry(entry.title()).or_insert(0) += 1;
    }
    let mut list = div()
        .id("plugin-list")
        .flex_1()
        .min_h_0()
        .p(px(5.))
        .flex()
        .flex_wrap()
        .content_start()
        .bg(rgb(t.bg))
        .overflow_y_scroll()
        .track_scroll(&this.document.manager.list_scroll);
    let share = 1. / this.library_columns() as f32;
    for entry in entries {
        let repeated = names[&entry.title()] > 1;
        list = list.child(
            div()
                .w(relative(share))
                .h(px(HEIGHT))
                .flex_shrink_0()
                .p(px(3.))
                .child(card(this, entry, repeated, cx)),
        );
    }
    if entries.is_empty() {
        list = list.child(
            div()
                .w_full()
                .py_5()
                .text_center()
                .text_size(px(font::BODY))
                .text_color(rgb(t.muted))
                .child("No matching plugins"),
        );
    }
    list
}

fn card(
    this: &Preview,
    entry: &CatalogEntry,
    repeated: bool,
    cx: &mut Context<Preview>,
) -> Stateful<Div> {
    let t = this.theme;
    let handle = entry.handle.clone();
    let selected = this.document.manager.selected.as_ref() == Some(&handle);
    let unavailable = entry.availability != "available";
    let (device, identity) = (entry.device(), entry.identity());
    let title = entry.title();
    let label = if repeated {
        format!("{title} · {} {}", entry.vendor, entry.plugin_version)
    } else {
        title
    };
    let (note, color) = if unavailable {
        ("Unavailable".to_owned(), t.danger)
    } else if let Some(label) = entry
        .registry_status
        .as_ref()
        .filter(|s| s.status == "available")
    {
        (label.label(), t.accent)
    } else {
        let purpose = identity.map_or(entry.vendor.as_str(), |i| i.tagline);
        (purpose.to_owned(), t.muted)
    };
    let glow = identity.map_or(t.accent, |i| i.accent);
    let mark = match identity {
        Some(identity) => mark(identity.mark, legible(identity.accent, t.panel, 3.5), 32.),
        None => div()
            .size(px(32.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius::LG))
            .bg(rgb(t.button))
            .child(device.glyph(if unavailable { t.faint } else { t.muted }, 19.)),
    };
    let (rows, key) = (this.document.manager.rows.clone(), handle.clone());
    div()
        .id(SharedString::from(handle.clone()))
        .relative()
        .size_full()
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(radius::LG))
        .cursor_pointer()
        .bg(linear_gradient(
            90.,
            linear_color_stop(
                rgb(crate::ui::theme::mix(
                    t.raised,
                    glow,
                    if t.dark { 0.10 } else { 0.07 },
                )),
                0.,
            ),
            linear_color_stop(rgb(t.raised), 0.7),
        ))
        .border_1()
        .border_color(if selected {
            rgb(t.accent)
        } else {
            rgb(t.border)
        })
        .hover(move |d| d.border_color(alpha(glow, 0.75)))
        .child(
            canvas(
                move |area, _, _| {
                    rows.borrow_mut().insert(key.clone(), area);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        .child(mark)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(font::TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(font::CAPTION))
                        .text_color(rgb(color))
                        .child(note),
                ),
        )
        .when(!unavailable && !entry.usages.is_empty(), |d| {
            let count = entry.usages.len();
            d.child(
                div()
                    .flex_shrink_0()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded_full()
                    .bg(rgb(t.button))
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(t.muted))
                    .child(format!("×{count}")),
            )
        })
        // Press selects (double press opens usages) and arms a drag onto the mixer.
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.press_library_row(handle.clone(), event, window, cx);
                cx.stop_propagation();
                cx.notify();
            }),
        )
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/library/card.rs"]
mod tests;
