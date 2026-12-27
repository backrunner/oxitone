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
    let mut tabs = div()
        .flex()
        .items_center()
        .gap_1()
        .px_2()
        .min_h(px(if plate.is_some() {
            nameplate::HEIGHT
        } else {
            33.
        }))
        .flex_wrap()
        .flex_shrink_0()
        .when(plate.is_none(), |d| d.border_b_1())
        .border_color(rgb(t.border))
        .when(!builtin, |d| d.bg(rgb(t.panel)))
        .children(plate.map(|skin| nameplate::brand(this, skin, t)))
        .when(builtin && plate.is_none() && !this.single_page(), |d| {
            d.child(
                div()
                    .mx_1()
                    .flex()
                    .items_center()
                    .child(this.device.glyph(t.accent, 20.)),
            )
        });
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
            for page in &layout.pages {
                let id = page.id.clone();
                tabs = tabs.child(
                    t.tab(
                        format!("panel-page-{id}"),
                        page.title.clone(),
                        this.page == id,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus(window, cx);
                        this.page = id.clone();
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
                .on_click(cx.listener(|this, _, _, cx| {
                    this.tab = DetailTab::Panel;
                    this.scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                })),
        );
        for (tab, title) in [
            (DetailTab::Parameters, "Parameters"),
            (DetailTab::Resources, "Assets"),
            (DetailTab::Plugin, "Info"),
        ] {
            tabs = tabs.child(t.tab(title, title, this.tab == tab).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.tab = tab;
                    this.scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                },
            )));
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
            .on_click(cx.listener(|this, _, _, cx| {
                this.tab = DetailTab::Parameters;
                this.choice_open = None;
                this.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            })),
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
