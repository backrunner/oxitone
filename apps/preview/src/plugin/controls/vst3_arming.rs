//! Arming is local selection. Only Start recording submits a document request.
use crate::{
    plugin::{details::ParameterDetail, panel::window::PluginWindow},
    ui::{controls::tip, tokens::font},
    vst3::recording::{Mode, PARAMETER_LIMIT},
};
use gpui::{prelude::*, *};

pub fn recordable(p: &ParameterDetail) -> Option<u32> {
    if p.host || p.spec.automation != Some(true) {
        return None;
    }
    p.spec.id.parse().ok()
}

pub fn modes(this: &PluginWindow, cx: &Context<PluginWindow>) -> Div {
    let t = this.theme;
    let mut controls = t.tool_group();
    for (key, label, mode) in [
        ("vst3-record-touch", "Touch", Mode::Touch),
        ("vst3-record-write", "Write", Mode::Write),
    ] {
        let selected = this.recording_selection.mode == mode;
        controls = controls.child(
            t.tool(key, label, selected)
                .px_2()
                .relative()
                .child(super::input::marker(this, format!("record:{label}")))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.recording_selection.mode = mode;
                    this.focus(window, cx);
                    cx.notify();
                })),
        );
    }
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .flex_wrap()
        .child(controls)
        .child(
            div()
                .flex_1()
                .min_w(px(68.))
                .text_size(px(font::SMALL))
                .text_color(rgb(t.muted))
                .child(format!(
                    "{} / {PARAMETER_LIMIT} armed",
                    this.recording_selection.parameters.len()
                )),
        )
}

fn button(
    this: &PluginWindow,
    id: u32,
    name: &str,
    compact: bool,
    cx: &Context<PluginWindow>,
) -> Stateful<Div> {
    let t = this.theme;
    let selected = this.recording_selection.parameters.contains(&id);
    let enabled = this.recording_selection.can_toggle(id);
    let label = if compact {
        if selected {
            "Armed".into()
        } else {
            "Arm".into()
        }
    } else {
        format!("{id}   {name}")
    };
    let help = if enabled {
        format!("{name} · {id}")
    } else {
        format!("Disarm a parameter first · {PARAMETER_LIMIT} selected")
    };
    t.tool(
        format!("vst3-record-param-{id}"),
        SharedString::from(label),
        selected,
    )
    .relative()
    .child(super::input::marker(this, format!("record:{id}")))
    .px_1()
    .when(compact, |d| d.w(px(52.)))
    .when(!compact, |d| d.max_w(px(this.width - 30.)).truncate())
    .when(!enabled, |d| d.opacity(0.45).cursor(CursorStyle::Arrow))
    .tooltip(move |_, cx| tip(t, help.clone(), cx))
    .on_click(cx.listener(move |this, _, window, cx| {
        this.recording_selection.toggle(id);
        this.focus(window, cx);
        cx.notify();
    }))
}

/// Large descriptors share the list's search, scrollbar and visible cells.
pub fn inline(this: &PluginWindow, p: &ParameterDetail, cx: &Context<PluginWindow>) -> Div {
    let mut slot = div().w(px(56.)).flex_shrink_0().pl_1();
    if let Some(id) = recordable(p) {
        slot = slot.child(button(this, id, &p.spec.label, true, cx));
    }
    slot
}

/// Preserve compact and authored layouts. Expose the vendor ID even when
/// several parameters share a name.
pub fn choices(this: &PluginWindow, cx: &Context<PluginWindow>) -> Div {
    let t = this.theme;
    let entries: Vec<_> = this
        .details
        .iter()
        .flat_map(|d| &d.parameters)
        .filter_map(|p| recordable(p).map(|id| (id, &p.spec.label)))
        .collect();
    let pages = entries.len().div_ceil(16);
    let page = this.recording_selection.page.min(pages.saturating_sub(1));
    let mut choices = div().flex().flex_wrap().gap_1();
    for &(id, name) in entries.iter().skip(page * 16).take(16) {
        choices = choices.child(button(this, id, name, false, cx));
    }
    let mut content = div().flex().flex_col().gap_1().child(choices);
    if pages > 1 {
        let mut navigation = div().flex().items_center().gap_2();
        for (id, label, next) in [
            ("vst3-record-prev", "Previous", page.saturating_sub(1)),
            ("vst3-record-next", "Next", (page + 1).min(pages - 1)),
        ] {
            navigation = navigation.child(
                t.ghost(id, label)
                    .opacity(if next == page { 0.4 } else { 1. })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.recording_selection.page = next;
                        cx.notify();
                    })),
            );
        }
        content = content.child(navigation.child(t.label(format!("{} / {pages}", page + 1))));
    }
    content
}
