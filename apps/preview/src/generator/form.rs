//! Connection settings and native text fields. Only the active field mounts an
//! editor, so a long schema never creates a cursor timer for every parameter.
use super::state::GeneratorInputTarget as Target;
use crate::{
    app::preview::Preview,
    ui::tokens::{font, radius},
};
use gpui::{prelude::*, *};
use gpui_component::{
    input::{AnyInputState, Input, Textarea},
    Sizable,
};

/// Only native capture scenarios collect hit regions.
pub(super) fn marker(this: &Preview, id: impl FnOnce() -> String) -> Option<impl IntoElement> {
    let areas = this.document.generators.areas.clone()?;
    let id = id();
    Some(
        canvas(
            move |area, _, _| {
                areas.borrow_mut().insert(id.clone(), area);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full(),
    )
}

pub(super) fn field(
    this: &Preview,
    label: &str,
    target: Target,
    value: String,
    multi: bool,
    cx: &Context<Preview>,
) -> Div {
    let t = this.theme;
    let height = px(if multi { 64. } else { 28. });
    let region = div().h(height).min_w_0().w_full().flex_shrink_0();
    if let Some(editor) = this
        .document
        .generators
        .active_input
        .as_ref()
        .filter(|e| e.target == target)
    {
        let label = label.to_owned();
        return match &editor.input {
            AnyInputState::Input(input) => {
                region.child(Input::new(input).small().h(height).aria_label(label))
            }
            AnyInputState::Textarea(input) => {
                region.child(Textarea::new(input).small().h(height).aria_label(label))
            }
            _ => unreachable!(),
        };
    }
    let id = format!("generator-{target:?}");
    let empty = value.is_empty();
    let shown = if empty {
        match target {
            Target::McpId => "e.g. studio.generator",
            Target::McpName => "Display name",
            Target::McpUrl => "https://…",
            Target::McpTokenEnv => "Optional · environment variable name",
            Target::McpCommand => "Executable or full path",
            Target::McpArgs => "Optional · space-separated arguments",
            Target::StartBeat | Target::DurationBeats => "Beats",
            Target::Field(_) => "",
        }
        .to_owned()
    } else {
        value.clone()
    };
    region.child(
        div()
            .id(SharedString::from(id.clone()))
            .relative()
            .size_full()
            .flex()
            .min_w_0()
            .px_2()
            .overflow_hidden()
            .rounded(px(radius::SM))
            .bg(rgb(t.bg))
            .border_1()
            .border_color(rgb(t.border))
            .hover(move |s| s.border_color(rgb(t.border_strong)))
            .cursor(CursorStyle::IBeam)
            .text_size(px(font::SMALL))
            .line_height(px(17.))
            .text_color(rgb(if empty { t.muted } else { t.text }))
            .when(multi, |d| d.py_1().items_start())
            .when(!multi, |d| d.items_center())
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .when(!multi, |d| d.truncate())
                    .child(shown),
            )
            .children(marker(this, || id))
            .on_click(cx.listener(move |this, _, w, cx| {
                this.edit_generator_field(target.clone(), value.clone(), multi, w, cx);
            })),
    )
}

pub(super) fn input_chip(
    this: &Preview,
    label: &'static str,
    target: Target,
    value: String,
    cx: &Context<Preview>,
) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .gap_1()
        .items_center()
        .child(this.theme.label(label))
        .child(
            div()
                .w(px(64.))
                .child(field(this, label, target, value, false, cx)),
        )
}

pub(super) fn connection(this: &Preview, cx: &Context<Preview>) -> Div {
    let t = this.theme;
    let ui = &this.document.generators;
    let stdio = ui.mcp_transport == "stdio";
    let mut modes = div().flex().items_center().flex_wrap().gap_1();
    for (mode, label) in [("http", "HTTP"), ("stdio", "Stdio")] {
        modes = modes.child(
            t.tool(format!("gen-tr-{mode}"), label, ui.mcp_transport == mode)
                .relative()
                .children(marker(this, || format!("transport:{mode}")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.commit_generator_field() {
                        this.document.generators.mcp_transport = mode.into();
                    }
                    cx.notify();
                })),
        );
    }
    modes =
        modes
            .child(div().flex_1())
            .child(
                t.ghost("gen-suno-preset", "Suno MCP preset")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.prefill_suno_mcp();
                        cx.notify();
                    })),
            );
    let mut form = div().flex().flex_col().gap_2().flex_shrink_0().child(modes);
    let settings = if stdio {
        [
            ("Command", Target::McpCommand, &ui.mcp_command),
            ("Arguments", Target::McpArgs, &ui.mcp_args),
        ]
    } else {
        [
            ("Endpoint URL", Target::McpUrl, &ui.mcp_url),
            (
                "Token environment variable",
                Target::McpTokenEnv,
                &ui.mcp_token_env,
            ),
        ]
    };
    for (name, target, text) in [
        ("ID", Target::McpId, &ui.mcp_id),
        ("Name", Target::McpName, &ui.mcp_name),
    ]
    .into_iter()
    .chain(settings)
    {
        form = form.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(t.label(name))
                .child(field(this, name, target, text.clone(), false, cx)),
        );
    }
    form.child(
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(font::SMALL))
                    .text_color(rgb(t.muted))
                    .child(if stdio {
                        "This connection is saved on this Mac."
                    } else {
                        "Use a variable name here. Keep the token in your environment."
                    }),
            )
            .child(
                t.primary("gen-mcp-save", "Connect")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.submit_add_mcp();
                        cx.notify();
                    })),
            ),
    )
}
