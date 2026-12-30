//! One open list per generator. Keep the active field in place, including
//! when the destination is near the end of a long arrangement.
use super::{fields, form::marker};
use crate::{
    app::preview::Preview,
    ui::{
        controls::tip,
        icons::{icon, Icon},
    },
    workspace::windows::manager::WindowId,
};
use gpui::{prelude::*, *};
use serde_json::Value;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Target {
    Track,
    Field { key: String, id: String },
}

pub(crate) struct Picker {
    target: Target,
    position: Point<Pixels>,
    scroll: UniformListScrollHandle,
    selected: usize,
    cursor: usize,
    len: usize,
}

fn options<'a>(this: &'a Preview, id: &str) -> Option<&'a [String]> {
    this.active_generator_action(this.active_generator()?)?
        .fields
        .iter()
        .find(|f| f.id == id)?
        .options
        .as_deref()
}

fn track(this: &Preview, row: usize) -> String {
    if let Some(index) = row.checked_sub(1) {
        let name = this
            .project
            .as_ref()
            .and_then(|p| p.snapshot.tracks.get(index))
            .and_then(|t| t.name.as_deref())
            .filter(|s| !s.is_empty());
        name.map_or_else(|| format!("Track {row}"), |name| format!("{row} · {name}"))
    } else {
        "New track".into()
    }
}

pub(super) fn button(
    this: &Preview,
    target: Target,
    label: &str,
    cx: &Context<Preview>,
) -> Stateful<Div> {
    let t = this.theme;
    let open = this
        .document
        .generators
        .picker
        .as_ref()
        .is_some_and(|m| m.target == target);
    let tracks = target == Target::Track;
    let (key, title) = match &target {
        Target::Track => (
            "destination".to_owned(),
            track(this, this.effective_target_track().map_or(0, |i| i + 1)),
        ),
        Target::Field { id, .. } => (format!("options:{id}"), label.to_owned()),
    };
    let selected = title.clone();
    t.button(format!("gen-select-{key}"), "")
        .when(tracks, |d| d.max_w(px(128.)))
        .when(!tracks, |d| d.w_full())
        .gap_1()
        .relative()
        .child(
            div()
                .min_w_0()
                .truncate()
                .when(!tracks, |d| d.flex_1())
                .child(title.clone()),
        )
        .child(icon(
            if open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            },
            t.muted,
        ))
        .tooltip(move |_, cx| {
            tip(
                t,
                if tracks {
                    format!("Destination · {title}")
                } else {
                    title.clone()
                },
                cx,
            )
        })
        .children(marker(this, || key))
        .on_click(cx.listener(move |this, event: &ClickEvent, w, cx| {
            if this.commit_generator_field() {
                let (len, current) = match &target {
                    Target::Track => (
                        this.project
                            .as_ref()
                            .map_or(1, |p| p.snapshot.tracks.len() + 1),
                        this.effective_target_track().map_or(0, |i| i + 1),
                    ),
                    Target::Field { id, .. } => {
                        let values = options(this, id).unwrap_or_default();
                        (
                            values.len(),
                            values.iter().position(|v| v == &selected).unwrap_or(0),
                        )
                    }
                };
                let scroll = UniformListScrollHandle::new();
                scroll.scroll_to_item(current, ScrollStrategy::Center);
                this.document.generators.picker = (!open && len > 0).then(|| Picker {
                    target: target.clone(),
                    position: event.position(),
                    scroll,
                    selected: current,
                    cursor: current,
                    len,
                });
                this.workspace_focus.focus(w, cx);
            }
            cx.notify();
        }))
}

fn accept(this: &mut Preview, index: usize) {
    let Some(menu) = this.document.generators.picker.take() else {
        return;
    };
    if index >= menu.len {
        return;
    }
    match menu.target {
        Target::Track => this.document.generators.target_track = index.checked_sub(1),
        Target::Field { key, id } => {
            if let Some(value) = options(this, &id)
                .and_then(|items| items.get(index))
                .cloned()
            {
                fields::set(this, &key, &id, Value::String(value));
            }
        }
    }
}

impl Preview {
    pub(crate) fn generator_picker_key(&mut self, key: &str) -> bool {
        if self.document.windows.front() != Some(WindowId::Generators) {
            return false;
        }
        let Some(m) = self.document.generators.picker.as_mut() else {
            return false;
        };
        match key {
            "escape" => self.document.generators.picker = None,
            "enter" => {
                let row = m.cursor;
                accept(self, row);
            }
            "up" | "down" | "home" | "end" => {
                m.cursor = match key {
                    "up" => m.cursor.saturating_sub(1),
                    "down" => (m.cursor + 1).min(m.len - 1),
                    "home" => 0,
                    _ => m.len - 1,
                };
                m.scroll.scroll_to_item(m.cursor, ScrollStrategy::Nearest);
            }
            _ => return false,
        }
        true
    }
}

fn row(this: &Preview, index: usize, cx: &Context<Preview>) -> Stateful<Div> {
    let t = this.theme;
    let menu = this.document.generators.picker.as_ref().unwrap();
    let (label, key) = match &menu.target {
        Target::Track => (track(this, index), format!("track:{index}")),
        Target::Field { id, .. } => {
            let v = options(this, id)
                .and_then(|a| a.get(index))
                .cloned()
                .unwrap_or_default();
            let key = format!("select:{id}:{v}");
            (v, key)
        }
    };
    t.tool(format!("gen-menu-{index}"), "", index == menu.cursor)
        .relative()
        .h(px(28.))
        .w_full()
        .gap_1()
        .justify_start()
        .child(div().flex_1().min_w_0().truncate().child(label.clone()))
        .when(index == menu.selected, |d| {
            d.child(icon(Icon::Check, t.accent))
        })
        .tooltip(move |_, cx| tip(t, label.clone(), cx))
        .children(marker(this, || key))
        .on_click(cx.listener(move |this, _, _, cx| {
            accept(this, index);
            cx.notify();
        }))
}

pub(super) fn overlay(this: &Preview, cx: &mut Context<Preview>) -> Option<impl IntoElement> {
    let menu = this.document.generators.picker.as_ref()?;
    let windows = &this.document.windows;
    let frame = windows.bounds(WindowId::Generators);
    let left = windows.desktop.get().left() + px(frame.x + 8.);
    let width = px(238.);
    let x = (menu.position.x - width / 2.)
        .clamp(left, (left + px(frame.width - 16.) - width).max(left));
    let above = menu.position.y > windows.desktop.get().top() + px(frame.y + frame.height * 0.5);
    let y = menu.position.y + px(if above { -17. } else { 17. });
    let list = uniform_list(
        "generator-options",
        menu.len,
        cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
            range.map(|i| row(this, i, cx)).collect::<Vec<_>>()
        }),
    )
    .track_scroll(&menu.scroll)
    .h(px(menu.len.min(7) as f32 * 28.))
    .w_full();
    let body = this
        .theme
        .surface()
        .id("generator-menu")
        .occlude()
        .w(width)
        .p_1()
        .child(list)
        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
            this.document.generators.picker = None;
            cx.stop_propagation();
            cx.notify();
        }));
    Some(
        deferred(
            anchored()
                .anchor(if above {
                    Anchor::BottomLeft
                } else {
                    Anchor::TopLeft
                })
                .position(point(x, y))
                .snap_to_window_with_margin(px(8.))
                .child(body),
        )
        .with_priority(1),
    )
}
