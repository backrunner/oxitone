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
                    this.workspace_focus.focus(window);
                    cx.notify();
                })),
        );
    }
    let mut tools = div().flex().items_center().gap_2().child(row);
    if this.document.view.is_some() {
        let has_sample = this.selected_sample_clip_ref().is_some();
        tools = tools.child(
            this.theme
                .tool(
                    "arrange-generate",
                    "Generate",
                    this.document.generators.open,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_generator_for_arrangement(false);
                    this.workspace_focus.focus(window);
                    cx.notify();
                })),
        );
        if has_sample {
            tools = tools.child(this.theme.ghost("arrange-transform", "Transform").on_click(
                cx.listener(|this, _, window, cx| {
                    this.open_generator_for_arrangement(true);
                    this.workspace_focus.focus(window);
                    cx.notify();
                }),
            ));
        }
    }
    tools
}
