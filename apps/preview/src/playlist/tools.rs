use crate::{app::preview::Preview, piano::state::NoteTool, ui::icons::Icon};
use gpui::{prelude::*, *};
pub fn view(this: &Preview, cx: &Context<Preview>) -> Div {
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
    let mut tools = div().flex().items_center().gap_2().child(row);
    if this.document.view.is_some() {
        let has_sample = this.selected_sample_clip_ref().is_some();
        if this.document_ready() {
            tools = tools
                .child(
                    this.theme
                        .ghost("arrange-add-track", "+ Track")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.document_request(
                                crate::document::wire::DocumentOperation::Project {
                                    edit: crate::document::project_edit::ProjectEdit::CreateTrack {
                                        name: None,
                                        channels: None,
                                        tempo: None,
                                    },
                                },
                            );
                            this.workspace_focus.focus(window, cx);
                            cx.notify();
                        })),
                )
                .child(
                    this.theme
                        .ghost("arrange-add-pattern", "+ Pattern")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.document_request(
                                crate::document::wire::DocumentOperation::Project {
                                    edit:
                                        crate::document::project_edit::ProjectEdit::CreatePattern {
                                            length_beats: 4.0,
                                            name: None,
                                        },
                                },
                            );
                            this.workspace_focus.focus(window, cx);
                            cx.notify();
                        })),
                )
                .when(this.document.playlist.selected.is_some(), |d| {
                    d.child(
                        this.theme
                            .ghost("arrange-split", "Split")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.split_selected_clip();
                                this.workspace_focus.focus(window, cx);
                                cx.notify();
                            })),
                    )
                });
        }
        tools = tools.child(
            this.theme
                .tool(
                    "arrange-generate",
                    "Generate",
                    this.document.generators.open,
                )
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
