//! A single navigation strip for sound pages; inspection stays behind one entry.
use crate::{
    plugin::{
        controls::sample_slots,
        panel::window::{DetailTab, PluginWindow},
        skin::nameplate,
    },
    ui::icons::Icon,
};
use gpui::{prelude::*, *};

pub fn view(this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let t = this.panel_theme();
    let builtin = this.device != crate::plugin::appearance::Device::External;
    let plate = this.identity().filter(|_| this.nameplate());
    let wordmark = this.authored_title();
    let mut tabs = div()
        .flex()
        .items_center()
        .gap_1()
        .px_2()
        .min_h(px(if plate.is_some() {
            nameplate::HEIGHT
        } else if wordmark.is_some() {
            38.
        } else {
            33.
        }))
        .flex_wrap()
        .flex_shrink_0()
        .when(plate.is_none(), |d| d.border_b_1())
        .border_color(rgb(t.border))
        .when(!builtin, |d| d.bg(rgb(t.panel)))
        .children(plate.map(|skin| nameplate::brand(this, skin, t)))
        .children(wordmark.map(|title| super::authored::wordmark(title, this)));
    let source = (this.tab == DetailTab::Panel)
        .then(|| sample_slots::header_source(this))
        .flatten();
    if this.tab == DetailTab::Panel {
        if this.single_page() {
            if let Some(key) = source {
                tabs = tabs.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(sample_slots::source(this, key, cx)),
                );
            } else if let Some(details) = this
                .details
                .as_ref()
                .filter(|d| plate.is_none() && !d.parameters.iter().any(|p| p.host))
            {
                tabs = tabs.child(
                    div()
                        .text_size(px(crate::ui::tokens::font::TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t.text))
                        .max_w(px(162.))
                        .truncate()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(this.device.glyph(t.accent, 18.))
                        .child(details.name.clone()),
                );
            }
            tabs = tabs.child(crate::plugin::controls::host::view(this, cx));
        } else if let Some(layout) = &this.panel {
            let pages = &layout.pages;
            if wordmark.is_some() && pages.len() == 1 {
                let title = &pages[0].title;
                if title != &layout.title && title != "Controls" && this.width >= 500. {
                    tabs = tabs.child(t.label(title.clone()));
                }
            }
            for page in pages
                .iter()
                .filter(|_| wordmark.is_none() || pages.len() > 1)
            {
                let id = page.id.clone();
                let key = format!("page:{id}");
                let bounds = this.parameter_bounds.clone();
                tabs = tabs.child(
                    t.tab(
                        format!("panel-page-{id}"),
                        page.title.clone(),
                        this.page == id,
                    )
                    .relative()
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
                    .when(
                        this.device == crate::plugin::appearance::Device::Wave && this.width < 540.,
                        |d| d.px_1(),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus(window, cx);
                        this.page = id.clone();
                        this.section = 0;
                        this.graph_selected = None;
                        this.compact_plot = 0;
                        this.choice_open = None;
                        this.scroll.set_offset(point(px(0.), px(0.)));
                        cx.notify();
                    })),
                );
            }
        }
    } else {
        tabs = tabs.child(
            t.icon_button("panel-back", Icon::Left, "Back to controls")
                .relative()
                .child(crate::plugin::controls::input::marker(
                    this,
                    "nav:back".into(),
                ))
                .on_click(cx.listener(|this, _, w, cx| this.change_tab(DetailTab::Panel, w, cx))),
        );
        for (tab, title) in [
            (DetailTab::Parameters, "Parameters"),
            (DetailTab::Resources, "Assets"),
            (DetailTab::Plugin, "Info"),
        ] {
            tabs = tabs.child(
                t.tab(title, title, this.tab == tab)
                    .on_click(cx.listener(move |this, _, w, cx| this.change_tab(tab, w, cx))),
            );
        }
    }
    // Wrap the actions together when an instrument has too many pages for one line.
    let mut actions = div()
        .flex()
        .items_center()
        .gap_1()
        .flex_shrink_0()
        .min_h(px(30.))
        .gap_2()
        .children(plate.and_then(|skin| nameplate::output(this, skin)));
    if !builtin && this.inline_host() {
        actions = actions.child(crate::plugin::controls::host::view(this, cx));
    }
    let oscillator = this.tab == DetailTab::Panel
        && this.panel.as_ref().is_some_and(|p| {
            p.pages
                .iter()
                .filter(|p| p.id == this.page)
                .flat_map(|p| &p.groups)
                .flat_map(|g| &g.controls)
                .any(|c| matches!(c, crate::plugin::layout::model::Control::Oscillator { .. }))
        });
    if oscillator {
        actions = actions.children(this.section_bar(cx));
        let mut segment = t.tool_group();
        for stacked in [false, true] {
            let label = if stacked { "3D" } else { "2D" };
            segment = segment.child(
                t.tool(
                    format!("wave-view-{label}"),
                    label,
                    this.stacked_waveforms == stacked,
                )
                .h(px(21.))
                .px_2()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus(window, cx);
                    this.stacked_waveforms = stacked;
                    cx.notify();
                })),
            );
        }
        actions = actions.child(segment);
    }
    if this.tab == DetailTab::Panel {
        actions = actions.child(
            t.icon_button(
                "panel-inspect",
                Icon::Info,
                "Inspect parameters, assets and plugin information",
            )
            .relative()
            .child(crate::plugin::controls::input::marker(
                this,
                "nav:inspect".into(),
            ))
            .on_click(cx.listener(|this, _, w, cx| this.change_tab(DetailTab::Parameters, w, cx))),
        );
    }
    if this.tab == DetailTab::Plugin {
        actions = actions.child(
            t.button(
                "copy-plugin-reference",
                if this.copied { "Copied" } else { "Copy JSON" },
            )
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(details) = &this.details {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        serde_json::to_string_pretty(&details.source).unwrap(),
                    ));
                    this.copied = true;
                    cx.notify();
                }
            })),
        );
    } else if this
        .owner
        .upgrade()
        .is_some_and(|owner| owner.read(cx).document.view.is_some())
    {
        actions = actions.child(
            t.icon_button(
                "plugin-edit-source",
                Icon::Code,
                "Configure source values and editing scope",
            )
            .relative()
            .child({
                let bounds = this.source_button.clone();
                canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                    .absolute()
                    .inset_0()
                    .size_full()
            })
            .on_click(cx.listener(|this, _, window, cx| {
                let target = this.target.clone();
                let _ = this.owner.update(cx, |owner, cx| {
                    owner.edit_plugin_source(&target, window, cx)
                });
            })),
        );
    }
    tabs.when(source.is_none(), |d| d.child(div().flex_1()))
        .child(actions)
}
