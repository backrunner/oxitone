use super::tool_menu::{zoom_button, zoom_controls, ToolMenu};
use crate::{
    app::preview::Preview, piano::layout::NoteTool, ui::icons::Icon, workspace::layout::EditorMode,
};
use gpui::{prelude::*, *};

/// A complete zoom group takes 154 px. Keep it together, including when
/// switching from the short Clip label to Shared or changing the grid to Free.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToolLayout {
    HeaderZoom,
    MenuZoom,
    InlineZoom,
    Full,
}

impl ToolLayout {
    fn for_width(available: f32) -> Self {
        if available < 336. {
            Self::HeaderZoom
        } else if available < 448. {
            Self::MenuZoom
        } else if available < 616. {
            Self::InlineZoom
        } else {
            Self::Full
        }
    }
}

fn loop_button(this: &Preview, bounds: (f64, f64), cx: &mut Context<Preview>) -> impl IntoElement {
    this.theme
        .icon_button("loop-selection", Icon::Loop, "Loop clip")
        .on_click(cx.listener(move |this, _, _, cx| {
            this.loop_start = bounds.0;
            this.loop_end = bounds.1;
            this.loop_enabled = true;
            this.seek(bounds.0);
            if this.is_playing() {
                this.play();
            }
            cx.notify();
        }))
}

pub fn view(
    this: &Preview,
    width: f32,
    name: String,
    tint: u32,
    clip: Option<(f64, f64)>,
    cx: &mut Context<Preview>,
) -> impl IntoElement {
    let t = this.theme;
    let expanded = this.workspace.mode == EditorMode::Piano;
    let editable = this.document.view.is_some();
    let floating = this.document.windows.piano_open;
    let available = width - if floating && clip.is_some() { 32. } else { 0. };
    let layout = ToolLayout::for_width(available);
    let compact = layout != ToolLayout::Full;
    let narrow = layout == ToolLayout::HeaderZoom;
    let menu_zoom = matches!(layout, ToolLayout::HeaderZoom | ToolLayout::MenuZoom);
    let header_zoom = !floating && (narrow || (!editable && menu_zoom));
    let header = t
        .panel_header(Icon::Piano, "Piano roll")
        .when(editable, |d| d.border_b_0())
        .when(narrow, |d| d.px_1().gap(px(2.)))
        .child(if narrow {
            div().flex_1()
        } else {
            t.panel_context(Some(tint), name).flex_1()
        })
        .when(header_zoom, |d| d.child(zoom_button(this, cx)))
        .when_some(clip, |d, bounds| d.child(loop_button(this, bounds, cx)))
        .child(
            t.icon_button("piano-float", Icon::Restore, "Float / dock piano roll")
                .on_click(cx.listener(|this, _, window, cx| {
                    if this.document.windows.piano_open {
                        this.dock_editor(
                            crate::workspace::windows::manager::WindowId::Piano,
                            window,
                            cx,
                        );
                    } else {
                        this.float_editor(EditorMode::Piano);
                    }
                    cx.notify();
                })),
        )
        .child(
            t.icon_button(
                "piano-maximize",
                if expanded {
                    Icon::Restore
                } else {
                    Icon::Maximize
                },
                "Maximize / restore · F7",
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_editor(EditorMode::Piano, window, cx);
                cx.notify();
            })),
        );
    let mut tools = div()
        .id("piano-tools")
        .h(px(crate::ui::tokens::size::TOOLBAR))
        .flex_shrink_0()
        .px_2()
        .flex()
        .items_center()
        .gap(px(if compact { 2. } else { 8. }))
        .when(narrow, |d| d.px_1())
        .overflow_x_scroll()
        .border_b_1()
        .border_color(crate::app::preview::alpha(t.border, 0.8));
    if this.document.view.is_some() {
        let grid = if this.piano.magnet {
            this.piano.snap.label()
        } else {
            "Free"
        };
        let label = if compact {
            grid.split(' ').next().unwrap_or(grid)
        } else {
            grid
        };
        let mut group = t.tool_group().when(narrow, |d| d.px_0());
        for (id, icon, tip, tool) in [
            ("note-draw", Icon::Draw, "Draw · P", NoteTool::Draw),
            ("note-paint", Icon::Paint, "Paint · B", NoteTool::Paint),
            ("note-select", Icon::Select, "Select · E", NoteTool::Select),
        ] {
            group = group.child(
                t.icon_tool(id, icon, tip, this.piano.tool == tool)
                    .when(narrow, |d| d.w(px(24.)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.piano.tool = tool;
                        this.piano_focus.focus(window, cx);
                        cx.notify();
                    })),
            );
        }
        tools = tools.child(group).child(
            t.tool_group()
                .when(narrow, |d| d.px_0())
                .child(
                    t.icon_tool(
                        "note-magnet",
                        Icon::Magnet,
                        if this.piano.magnet {
                            "Magnet on · grid snap"
                        } else {
                            "Magnet off · free note placement"
                        },
                        this.piano.magnet,
                    )
                    .when(narrow, |d| d.w(px(24.)))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.piano.magnet = !this.piano.magnet;
                        this.piano_focus.focus(window, cx);
                        cx.notify();
                    })),
                )
                .child(
                    t.ghost("note-snap", label)
                        .when(compact, |button| {
                            button.px_1().tooltip(move |_, cx| {
                                crate::ui::controls::tip(t, format!("Grid · {grid}"), cx)
                            })
                        })
                        .child(crate::ui::icons::icon(Icon::ChevronDown, t.muted))
                        .gap_1()
                        .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                            this.piano.tool_menu =
                                Some(ToolMenu::Grid(event.position() + point(px(0.), px(16.))));
                            this.piano_focus.focus(window, cx);
                            cx.notify();
                        })),
                ),
        );
        tools = tools.child(this.pattern_controls(layout, cx));
    }
    if !editable && !this.document.windows.piano_open {
        return div()
            .w(px(width))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(rgb(t.panel))
            .child(header.when(!header_zoom, |d| {
                d.child(t.separator()).child(zoom_controls(this, cx))
            }));
    }
    div()
        .w(px(width))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(rgb(t.panel))
        .when(!this.document.windows.piano_open, |d| d.child(header))
        .child(
            tools
                .when_some(
                    clip.filter(|_| this.document.windows.piano_open),
                    |d, bounds| d.child(loop_button(this, bounds, cx)),
                )
                .child(div().flex_1())
                .when(!header_zoom, |d| {
                    if menu_zoom {
                        d.child(zoom_button(this, cx))
                    } else {
                        d.child(zoom_controls(this, cx))
                    }
                }),
        )
}
