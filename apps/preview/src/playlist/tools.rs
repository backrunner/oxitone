use crate::{
    app::preview::Preview,
    document::{project_edit::ProjectEdit, wire::DocumentOperation},
    piano::state::NoteTool,
    ui::icons::Icon,
};
use gpui::{prelude::*, *};
pub fn view(this: &Preview, width: f32, cx: &Context<Preview>) -> Div {
    let mut row = this.theme.tool_group();
    for (id, tool, icon, tip) in [
        ("arrange-draw", NoteTool::Draw, Icon::Draw, "Draw · P"),
        ("arrange-paint", NoteTool::Paint, Icon::Paint, "Paint · B"),
        (
            "arrange-select",
            NoteTool::Select,
            Icon::Select,
            "Select · E / ⌘ drag",
        ),
    ] {
        row = row.child(
            this.theme
                .icon_tool(id, icon, tip, this.document.playlist.tool == tool)
                .size(px(24.))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.document.playlist.tool = tool;
                    this.document.playlist.focused = true;
                    this.workspace_focus.focus(window, cx);
                    cx.notify();
                })),
        );
    }
    let compact = width < 620.;
    let mut tools = div()
        .flex()
        .items_center()
        .gap(px(if compact { 4. } else { 8. }))
        .child(row);
    if this.document.view.is_some() {
        let has_sample = this.selected_sample_clip_ref().is_some();
        let ready = this.document_ready();
        let can_create = ready
            || (this.code.conflict.is_none() && (this.code.dirty || this.code.request.is_some()));
        let button = |id: &'static str, label: &'static str| {
            this.theme
                .ghost(id, label)
                .when(compact, |button| button.px_1())
        };
        for (id, label, edit) in [
            (
                "arrange-add-track",
                "+ Track",
                ProjectEdit::CreateTrack {
                    name: None,
                    channels: None,
                    tempo: None,
                },
            ),
            (
                "arrange-add-pattern",
                "+ Pattern",
                ProjectEdit::CreatePattern {
                    length_beats: 4.,
                    place_on_new_track: None,
                    name: None,
                },
            ),
        ] {
            tools = tools.child(
                button(id, label)
                    .when(!can_create, |d| d.opacity(0.45))
                    .when(can_create, |d| {
                        d.on_click(cx.listener(move |this, _, window, cx| {
                            this.after_code(DocumentOperation::Project { edit: edit.clone() }, cx);
                            this.workspace_focus.focus(window, cx);
                        }))
                    }),
            );
        }
        if this.document.playlist.selected.is_some() {
            tools = tools.child(
                button("arrange-split", "Split")
                    .when(!ready, |d| d.opacity(0.45))
                    .when(ready, |d| {
                        d.on_click(cx.listener(|this, _, window, cx| {
                            this.split_selected_clip();
                            this.workspace_focus.focus(window, cx);
                            cx.notify();
                        }))
                    }),
            );
        }
        tools = tools.child(
            this.theme
                .tool(
                    "arrange-generate",
                    "Generate",
                    this.document.generators.open,
                )
                .when(compact, |button| button.px_1())
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_generator_for_arrangement(false);
                    this.workspace_focus.focus(window, cx);
                    cx.notify();
                })),
        );
        if has_sample {
            tools = tools.child(this.theme.ghost("arrange-transform", "Transform").on_click(
                cx.listener(|this, _, window, cx| {
                    this.open_generator_for_arrangement(true);
                    this.workspace_focus.focus(window, cx);
                    cx.notify();
                }),
            ));
        }
    }
    tools
}
