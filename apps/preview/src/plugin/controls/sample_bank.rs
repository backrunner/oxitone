//! A single, paged row even for instruments with hundreds of mapped sounds.
use crate::{
    plugin::{
        panel::window::PluginWindow,
        sample_map::{BankPage, Keyboard},
    },
    ui::{
        controls::tip,
        icons::{icon, Icon},
        tokens::font,
    },
};
use gpui::{prelude::*, *};
use std::path::Path;

pub(super) fn view(this: &PluginWindow, bank: &Keyboard, cx: &mut Context<PluginWindow>) -> Div {
    let t = this.panel_theme();
    let page = BankPage::new(this.width, bank.slots.len(), this.sample_anchor);
    let mut row = div()
        .px_3()
        .mt_1()
        .h(px(28.))
        .w_full()
        .flex()
        .gap_1()
        .items_center();
    if page.pages > 1 {
        row = row.child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .w(px(94.))
                .flex_shrink_0()
                .child(step(this, page, false, cx))
                .child(
                    div()
                        .flex_1()
                        .text_center()
                        .text_size(px(font::CAPTION))
                        .text_color(rgb(t.muted))
                        .child(format!("{}/{}", page.number + 1, page.pages)),
                )
                .child(step(this, page, true, cx)),
        );
    }
    for slot in &bank.slots[page.start..page.end] {
        let sample = super::sample_strip::binding(this, &slot.key)
            .and_then(|id| this.project.snapshot.samples.iter().find(|s| s.id == id));
        let name = sample
            .and_then(|s| Path::new(&s.asset_uri).file_name()?.to_str())
            .unwrap_or("Choose…");
        let label = if slot.uses > 1 {
            format!("{} +{}", slot.title, slot.uses - 1)
        } else {
            slot.title.clone()
        };
        let description = format!("{} · {name}", slot.describe());
        let body = div()
            .h_full()
            .flex_1()
            .min_w_0()
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(font::CAPTION))
            .child(
                div()
                    .text_color(rgb(crate::plugin::plot::graph::keyboard::tint(
                        t, slot.color,
                    )))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .flex_shrink_0()
                    .child(label),
            )
            .child(div().flex_1().min_w_0().truncate().child(name.to_owned()))
            .child(icon(Icon::ChevronDown, t.muted));
        row = row.child(
            super::sample_target::target(body, &slot.key, this, cx)
                .tooltip(move |_, cx| tip(t, description.clone(), cx)),
        );
    }
    row
}

fn step(
    this: &PluginWindow,
    page: BankPage,
    next: bool,
    cx: &mut Context<PluginWindow>,
) -> impl IntoElement {
    let t = this.panel_theme();
    let key = if next { "samples-next" } else { "samples-prev" };
    let arrow = if next { Icon::Right } else { Icon::Left };
    let recorded = this.parameter_bounds.clone();
    t.ghost(key, "")
        .size(px(24.))
        .px_0()
        .relative()
        .child(icon(arrow, t.muted))
        .child(
            canvas(
                move |at, _, _| {
                    recorded.borrow_mut().insert(key.into(), at);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.sample_anchor = page.adjacent(next);
            this.resource_picker = None;
            cx.notify();
        }))
}
