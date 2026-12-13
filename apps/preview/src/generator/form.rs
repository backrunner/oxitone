//! MCP connection form, schema-driven action fields, and reusable input primitives.
use crate::{
    app::preview::Preview,
    generator::presets::default_field_value,
    generator::state::GeneratorInputTarget,
    generator::wire::GeneratorField,
    ui::tokens::{font, radius},
};
use gpui::{prelude::*, *};
use serde_json::Value;

pub fn add_mcp_card(this: &Preview, cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let ui = &this.document.generators;
    let is_stdio = ui.mcp_transport == "stdio";
    let mut card = div()
        .p_2()
        .rounded(px(radius::MD))
        .bg(rgb(t.bg))
        .border_1()
        .border_color(rgb(t.border))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    t.button("gen-suno-preset", "Suno MCP Preset")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.prefill_suno_mcp();
                            cx.notify();
                        })),
                )
                .child(
                    t.tool("gen-tr-http", "HTTP", !is_stdio)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.document.generators.mcp_transport = "http".into();
                            cx.notify();
                        })),
                )
                .child(
                    t.tool("gen-tr-stdio", "Stdio", is_stdio)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.document.generators.mcp_transport = "stdio".into();
                            cx.notify();
                        })),
                )
                .child(div().flex_1())
                .child(t.primary("gen-mcp-save", "Connect").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.submit_add_mcp();
                        cx.notify();
                    },
                ))),
        )
        .child(input_row(
            this,
            "ID",
            GeneratorInputTarget::McpId,
            ui.mcp_id.clone(),
            false,
            cx,
        ))
        .child(input_row(
            this,
            "Name",
            GeneratorInputTarget::McpName,
            ui.mcp_name.clone(),
            false,
            cx,
        ));
    if is_stdio {
        card = card
            .child(input_row(
                this,
                "Command",
                GeneratorInputTarget::McpCommand,
                ui.mcp_command.clone(),
                false,
                cx,
            ))
            .child(input_row(
                this,
                "Args",
                GeneratorInputTarget::McpArgs,
                ui.mcp_args.clone(),
                false,
                cx,
            ));
    } else {
        card = card
            .child(input_row(
                this,
                "URL",
                GeneratorInputTarget::McpUrl,
                ui.mcp_url.clone(),
                false,
                cx,
            ))
            .child(input_row(
                this,
                "Token Env",
                GeneratorInputTarget::McpTokenEnv,
                ui.mcp_token_env.clone(),
                false,
                cx,
            ));
    }
    card
}

pub fn fields_form(
    this: &Preview,
    handle: &str,
    action_id: &str,
    fields: &[GeneratorField],
    cx: &mut Context<Preview>,
) -> Div {
    let key = format!("{handle}/{action_id}");
    let values = this.document.generators.field_values.get(&key);
    let mut box_div = div().flex().flex_col().gap_2();
    for field in fields {
        let current = values
            .and_then(|map| map.get(&field.id))
            .cloned()
            .or_else(|| default_field_value(field));
        if field.kind == "toggle" {
            let on = current.as_ref().and_then(Value::as_bool).unwrap_or(false);
            let field_id = field.id.clone();
            let k = key.clone();
            box_div = box_div.child(
                div().flex().items_center().gap_2().child(
                    this.theme
                        .tool(format!("gen-f-{}", field.id), field.label.clone(), on)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.commit_generator_field() {
                                this.document.generators.active_input = None;
                            }
                            this.document
                                .generators
                                .field_values
                                .entry(k.clone())
                                .or_default()
                                .insert(field_id.clone(), Value::Bool(!on));
                            cx.notify();
                        })),
                ),
            );
        } else if field.kind == "select" {
            let options = field.options.as_deref().unwrap_or(&[]);
            let active = current.as_ref().and_then(Value::as_str).unwrap_or("");
            let mut row = div().flex().items_center().flex_wrap().gap_1().child(
                div()
                    .w(px(90.))
                    .text_size(px(font::SMALL))
                    .text_color(rgb(this.theme.muted))
                    .child(field.label.clone()),
            );
            for opt in options {
                let field_id = field.id.clone();
                let k = key.clone();
                let val = opt.clone();
                row = row.child(
                    this.theme
                        .tool(
                            format!("gen-sel-{}-{opt}", field.id),
                            opt.clone(),
                            active == opt,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.commit_generator_field() {
                                this.document.generators.active_input = None;
                            }
                            this.document
                                .generators
                                .field_values
                                .entry(k.clone())
                                .or_default()
                                .insert(field_id.clone(), Value::String(val.clone()));
                            cx.notify();
                        })),
                );
            }
            box_div = box_div.child(row);
        } else {
            let text = match current {
                Some(Value::String(s)) => s,
                Some(Value::Number(n)) => n.to_string(),
                _ => String::new(),
            };
            box_div = box_div.child(input_row(
                this,
                &field.label,
                GeneratorInputTarget::Field(field.id.clone()),
                text,
                field.kind == "textarea",
                cx,
            ));
        }
    }
    box_div
}

pub fn input_row(
    this: &Preview,
    label: &str,
    target: GeneratorInputTarget,
    value: String,
    multiline: bool,
    cx: &Context<Preview>,
) -> Div {
    let t = this.theme;
    let active = this
        .document
        .generators
        .active_input
        .as_ref()
        .filter(|(k, _)| k == &target);
    let shown = active.map_or_else(|| value.clone(), |(_, v)| format!("{v}|"));
    let field_box = div()
        .id(SharedString::from(format!("gen-input-{target:?}")))
        .flex_1()
        .min_w_0()
        .px_2()
        .flex()
        .rounded(px(radius::SM))
        .bg(rgb(t.bg))
        .border_1()
        .border_color(rgb(if active.is_some() { t.accent } else { t.border }))
        .cursor(CursorStyle::IBeam)
        .text_size(px(font::BODY))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.start_generator_field(target.clone(), value.clone());
            this.workspace_focus.focus(window, cx);
            cx.notify();
        }));
    let field_box = if multiline {
        field_box.min_h(px(54.)).py_1().items_start().child(shown)
    } else {
        field_box
            .h(px(26.))
            .items_center()
            .child(div().truncate().child(shown))
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .min_w_0()
        .child(
            div()
                .w(px(90.))
                .flex_shrink_0()
                .text_size(px(font::SMALL))
                .text_color(rgb(t.muted))
                .child(label.to_owned()),
        )
        .child(field_box)
}

pub fn input_chip(
    this: &Preview,
    label: &str,
    target: GeneratorInputTarget,
    value: String,
    cx: &Context<Preview>,
) -> Stateful<Div> {
    let t = this.theme;
    let active = this
        .document
        .generators
        .active_input
        .as_ref()
        .filter(|(k, _)| k == &target);
    let shown = active.map_or(value.clone(), |(_, v)| v.clone());
    div()
        .id(SharedString::from(format!("gen-chip-{target:?}")))
        .h(px(26.))
        .px_2()
        .flex()
        .items_center()
        .gap_1()
        .rounded(px(radius::SM))
        .bg(rgb(t.bg))
        .border_1()
        .border_color(rgb(if active.is_some() { t.accent } else { t.border }))
        .cursor(CursorStyle::IBeam)
        .text_size(px(font::SMALL))
        .child(div().text_color(rgb(t.muted)).child(format!("{label}:")))
        .child(shown)
        .on_click(cx.listener(move |this, _, window, cx| {
            this.start_generator_field(target.clone(), value.clone());
            this.workspace_focus.focus(window, cx);
            cx.notify();
        }))
}
