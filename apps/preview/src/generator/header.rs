//! Provider identity, scoped connection actions and the action switcher.
use super::{
    form::marker,
    wire::{GeneratorCatalogEntry as Entry, GeneratorCommand},
};
use crate::{
    app::preview::Preview,
    document::wire::DocumentOperation,
    ui::{
        controls::tip,
        icons::{icon, Icon},
        tokens::font,
    },
};
use gpui::{prelude::*, *};

fn identity(this: &Preview, selected: Option<&Entry>) -> Div {
    let t = this.theme;
    let mut brand = div()
        .min_h(px(36.))
        .min_w_0()
        .flex_1()
        .flex()
        .items_center()
        .gap_2()
        .child(icon(Icon::Wave, t.accent));
    let adding = this.document.generators.adding_mcp;
    let name = if adding {
        "Connect MCP"
    } else {
        selected.map_or("Generators", |e| &e.display_name)
    };
    let mut title = div().flex_1().min_w_0().flex().flex_col().child(
        div()
            .truncate()
            .font_family("Avenir Next")
            .font_weight(FontWeight::BOLD)
            .text_size(px(16.))
            .line_height(px(22.))
            .child(name.to_owned()),
    );
    if let Some(g) = selected.filter(|_| !adding) {
        let hint = format!(
            "{} · {}\n{} · v{}\n{}",
            g.display_name, g.generator_id, g.vendor, g.version, g.endpoint_label
        );
        title = title.child(
            div()
                .id("generator-info")
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .truncate()
                .child(format!(
                    "{} · v{} · {}",
                    g.vendor, g.version, g.endpoint_label
                ))
                .tooltip(move |_, cx| tip(t, hint.clone(), cx)),
        );
    }
    brand = brand.child(title);
    brand
}

pub(super) fn view(
    this: &Preview,
    entries: &[Entry],
    selected: Option<&Entry>,
    narrow: bool,
    cx: &Context<Preview>,
) -> Div {
    let ui = &this.document.generators;
    let t = this.theme;
    let mut root = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .min_w_0()
        .w_full()
        .bg(rgb(t.panel))
        .border_b_1()
        .border_color(rgb(t.border));
    let mut actions = div().flex().items_center().flex_wrap().gap_1();
    if let Some(g) = selected.filter(|_| !ui.adding_mcp) {
        if g.transport_kind != "module" {
            let handle = g.handle.clone();
            actions = actions.child(t.ghost("gen-inspect", "Inspect").on_click(cx.listener(
                move |this, _, _, cx| {
                    this.document_request(DocumentOperation::Generator {
                        command: GeneratorCommand::Inspect {
                            generator: handle.clone(),
                        },
                    });
                    cx.notify();
                },
            )));
        }
        if g.scope == "user" {
            let handle = g.handle.clone();
            actions = actions.child(
                t.ghost("gen-remove", "Remove")
                    .text_color(rgb(t.danger))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.document_request(DocumentOperation::Generator {
                            command: GeneratorCommand::RemoveMcp {
                                generator: handle.clone(),
                            },
                        });
                        cx.notify();
                    })),
            );
        }
    }
    if !entries.is_empty() || ui.adding_mcp {
        actions = actions.child(
            t.button(
                "gen-add-mcp",
                if ui.adding_mcp {
                    "Back"
                } else {
                    "+ Connect MCP"
                },
            )
            .relative()
            .children(marker(this, || "connect".into()))
            .on_click(cx.listener(|this, _, _, cx| {
                if this.commit_generator_field() {
                    let ui = &mut this.document.generators;
                    ui.adding_mcp = !ui.adding_mcp;
                    ui.picker = None;
                    ui.scroll.set_offset(Point::default());
                    ui.error = None;
                }
                cx.notify();
            })),
        );
    }
    root = root.child(
        div()
            .flex()
            .gap_1()
            .px_3()
            .py_2()
            .when(narrow && !entries.is_empty() && !ui.adding_mcp, |d| {
                d.flex_col()
            })
            .when(!narrow || entries.is_empty() || ui.adding_mcp, |d| {
                d.items_center()
            })
            .child(identity(this, selected))
            .child(actions),
    );
    if ui.adding_mcp {
        return root;
    }
    if entries.len() > 1 {
        let mut options = div().px_2().flex().items_center().flex_wrap().gap_1();
        for g in entries {
            let handle = g.handle.clone();
            let current = selected.is_some_and(|s| s.handle == g.handle);
            options = options.child(
                t.tool(format!("gen-pick-{handle}"), "", current)
                    .max_w_full()
                    .child(div().truncate().child(g.display_name.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.commit_generator_field() {
                            let ui = &mut this.document.generators;
                            ui.selected_generator = Some(handle.clone());
                            ui.selected_action = None;
                            ui.picker = None;
                            ui.scroll.set_offset(Point::default());
                        }
                        cx.notify();
                    })),
            );
        }
        root = root.child(options);
    }
    if let Some(entry) = selected {
        let action = this.active_generator_action(entry);
        let mut tabs = div().flex().items_center().px_2().flex_wrap().gap_1();
        for item in &entry.actions {
            let id = item.id.clone();
            let help = item
                .description
                .clone()
                .unwrap_or_else(|| item.title.clone());
            tabs = tabs.child(
                t.tab(
                    format!("gen-act-{id}"),
                    "",
                    action.is_some_and(|a| a.id == id),
                )
                .relative()
                .max_w_full()
                .child(div().truncate().child(item.title.clone()))
                .children(marker(this, || format!("action:{id}")))
                .tooltip(move |_, cx| tip(t, help.clone(), cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.commit_generator_field() {
                        let ui = &mut this.document.generators;
                        ui.selected_action = Some(id.clone());
                        ui.error = None;
                        ui.picker = None;
                        ui.scroll.set_offset(Point::default());
                    }
                    cx.notify();
                })),
            );
        }
        root = root.child(tabs);
    }
    root
}
