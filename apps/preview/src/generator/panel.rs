//! Optional MCP / module generator panel layout, action tabs, and active jobs.
use crate::{
    app::preview::Preview,
    document::wire::DocumentOperation,
    generator::form::{add_mcp_card, fields_form, input_chip},
    generator::state::GeneratorInputTarget,
    generator::wire::{GeneratorCatalogEntry, GeneratorCommand},
    ui::tokens::{font, radius},
};
use gpui::{prelude::*, *};

pub fn view(this: &Preview, cx: &mut Context<Preview>) -> AnyElement {
    let t = this.theme;
    let ui = &this.document.generators;
    let generators = this
        .document
        .view
        .as_ref()
        .map_or(&[][..], |v| v.generators.as_slice());
    let selected = this.active_generator();
    let action = selected.and_then(|g| this.active_generator_action(g));

    let mut body = div()
        .id("generators-scroll")
        .flex_1()
        .min_h_0()
        .min_w_0()
        .overflow_y_scroll()
        .track_scroll(&ui.scroll)
        .p_3()
        .flex()
        .flex_col()
        .gap_3()
        .bg(rgb(t.panel))
        .child(header_bar(this, generators, selected, cx));

    if let Some(error) = ui.error.as_ref().or_else(|| {
        selected.and_then(|g| {
            (g.status == "invalid")
                .then_some(g.diagnostic.as_ref())
                .flatten()
        })
    }) {
        body = body.child(
            div()
                .px_2()
                .py_1()
                .rounded(px(radius::SM))
                .bg(rgb(t.bg))
                .border_1()
                .border_color(rgb(t.danger))
                .text_size(px(font::SMALL))
                .text_color(rgb(t.danger))
                .child(error.clone()),
        );
    }

    if ui.adding_mcp {
        body = body.child(add_mcp_card(this, cx));
    }

    if let Some(entry) = selected {
        body = body
            .child(
                div()
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(t.muted))
                    .truncate()
                    .child(format!(
                        "{} · v{} · {} ({})",
                        entry.vendor, entry.version, entry.endpoint_label, entry.generator_id
                    )),
            )
            .child(action_tabs(this, entry, action.map(|a| a.id.as_str()), cx));
        if let Some(act) = action {
            body = body
                .child(context_bar(
                    this,
                    act.accepts_reference_audio.unwrap_or(false),
                    &act.kind,
                    cx,
                ))
                .child(fields_form(this, &entry.handle, &act.id, &act.fields, cx));
        }
    } else if !ui.adding_mcp {
        body = body.child(t.empty_state(
            "No generators connected",
            "Connect Suno MCP, a custom MCP server, or install a generator package",
        ));
    }

    let jobs = this
        .document
        .view
        .as_ref()
        .map_or(&[][..], |v| v.generator_jobs.as_slice());
    if !jobs.is_empty() {
        body = body.child(crate::generator::take_bin::jobs_view(this, jobs, cx));
    }

    body.child(crate::generator::take_bin::view(this, cx))
        .into_any_element()
}

fn header_bar(
    this: &Preview,
    generators: &[GeneratorCatalogEntry],
    selected: Option<&GeneratorCatalogEntry>,
    cx: &mut Context<Preview>,
) -> Div {
    let mut row = div().flex().items_center().flex_wrap().gap_1();
    for entry in generators {
        let handle = entry.handle.clone();
        let is_selected = selected.is_some_and(|s| s.handle == entry.handle);
        row = row.child(
            this.theme
                .tool(
                    format!("gen-pick-{}", entry.handle),
                    entry.display_name.clone(),
                    is_selected,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.commit_generator_field() {
                        this.document.generators.active_input = None;
                    }
                    this.document.generators.selected_generator = Some(handle.clone());
                    this.document.generators.selected_action = None;
                    cx.notify();
                })),
        );
    }
    row = row.child(div().flex_1());
    if let Some(entry) = selected {
        if entry.transport_kind != "module" {
            let handle = entry.handle.clone();
            row = row.child(
                this.theme
                    .ghost("gen-inspect", "Inspect")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.document_request(DocumentOperation::Generator {
                            command: GeneratorCommand::Inspect {
                                generator: handle.clone(),
                            },
                        });
                        cx.notify();
                    })),
            );
        }
        if entry.scope == "user" {
            let handle = entry.handle.clone();
            row = row.child(
                this.theme
                    .ghost("gen-remove", "Remove")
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
    row.child(
        this.theme
            .tool(
                "gen-add-mcp",
                "+ Connect MCP",
                this.document.generators.adding_mcp,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.commit_generator_field() {
                    this.document.generators.active_input = None;
                }
                this.document.generators.adding_mcp = !this.document.generators.adding_mcp;
                cx.notify();
            })),
    )
}

fn action_tabs(
    this: &Preview,
    entry: &GeneratorCatalogEntry,
    active_id: Option<&str>,
    cx: &mut Context<Preview>,
) -> Div {
    let mut row = this.theme.tool_group().overflow_hidden();
    for act in &entry.actions {
        let id = act.id.clone();
        row = row.child(
            this.theme
                .tool(
                    format!("gen-act-{}", act.id),
                    act.title.clone(),
                    active_id == Some(act.id.as_str()),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.commit_generator_field() {
                        this.document.generators.active_input = None;
                    }
                    this.document.generators.selected_action = Some(id.clone());
                    cx.notify();
                })),
        );
    }
    row
}

fn context_bar(this: &Preview, has_ref: bool, action_kind: &str, cx: &mut Context<Preview>) -> Div {
    let t = this.theme;
    let ui = &this.document.generators;
    let bpm = this.project.as_ref().map_or(120., |p| {
        p.snapshot.tempo_map.first().map_or(120., |s| s.bpm)
    });
    let mut row = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_2()
        .child(input_chip(
            this,
            "Start",
            GeneratorInputTarget::StartBeat,
            ui.start_beat.clone(),
            cx,
        ))
        .child(input_chip(
            this,
            "Beats",
            GeneratorInputTarget::DurationBeats,
            ui.duration_beats.clone(),
            cx,
        ))
        .child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child(format!("{bpm:.1} BPM")),
        )
        .child(
            t.ghost(
                "gen-track-pick",
                this.effective_target_track()
                    .map_or_else(|| "Track: New".into(), |i| format!("Track {}", i + 1)),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.commit_generator_field() {
                    this.document.generators.active_input = None;
                }
                let count = this.project.as_ref().map_or(0, |p| p.snapshot.tracks.len());
                let cur = this.effective_target_track();
                this.document.generators.target_track = match cur {
                    None if count > 0 => Some(0),
                    Some(i) if i + 1 < count => Some(i + 1),
                    _ => None,
                };
                cx.notify();
            })),
        );
    if has_ref {
        row = row.child(
            t.tool("gen-ref-toggle", "Ref Bounce", ui.reference_audio)
                .on_click(cx.listener(|this, _, _, cx| {
                    if !this.commit_generator_field() {
                        this.document.generators.active_input = None;
                    }
                    this.document.generators.reference_audio =
                        !this.document.generators.reference_audio;
                    cx.notify();
                })),
        );
    }
    if action_kind == "transformAudio" {
        let label = this
            .selected_sample_clip_ref()
            .map_or("Source: None".into(), |c| format!("Clip #{}", c.clip + 1));
        row = row.child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child(label),
        );
    }
    row.child(div().flex_1())
        .child(
            t.primary("gen-run", "Generate")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.submit_generator_run();
                    cx.notify();
                })),
        )
}
