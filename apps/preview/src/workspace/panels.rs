use crate::ui::{island::GUTTER, tokens::font};
use crate::{
    app::preview::Preview,
    workspace::layout::{DockMode, EditorMode, PanelLayout, ANALYSIS_BAR},
    workspace::resize::{divider, Resize},
    workspace::state::Axis,
};
use gpui::{prelude::*, *};

pub fn panels(this: &mut Preview, window: &Window, cx: &mut Context<Preview>) -> impl IntoElement {
    let t = this.theme;
    let bounds = this.workspace.bounds.clone();
    let measured = bounds.get().size;
    let width = f32::from(window.viewport_size().width)
        - 2. * GUTTER
        - if this.document.browser_open && this.workspace.browser_docked {
            this.workspace.browser_width + crate::workspace::layout::DIVIDER
        } else {
            0.
        }
        - if this.code_open() {
            this.code.width + crate::workspace::layout::DIVIDER
        } else {
            0.
        };
    let height = if measured.height > px(0.) {
        f32::from(measured.height)
    } else {
        f32::from(window.viewport_size().height) - 190.
    };
    let layout = PanelLayout::new(
        width,
        height,
        this.workspace.editor_height,
        this.workspace.piano_fraction,
        this.show_scopes.then_some(this.workspace.scopes_height),
    );
    let mode = this.workspace.mode;
    let mut content = div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                .absolute()
                .size_full(),
        );
    match mode {
        EditorMode::Split => {
            let piano = !this.document.windows.piano_open && this.workspace.dock != DockMode::Mixer;
            let mixer = !this.document.windows.mixer_open && this.workspace.dock != DockMode::Piano;
            let docked = this.workspace.dock_open && (piano || mixer);
            let limit = layout.arrangement_limit(f32::from(window.viewport_size().height), docked);
            content = content.child(
                island(
                    t,
                    crate::playlist::arrangement::view(this, width, limit, cx),
                )
                .flex_1()
                .min_h_0(),
            );
            if docked {
                content = content.child(divider(
                    "editor-height-divider",
                    Axis::Vertical,
                    Resize::Editor {
                        height: layout.editor,
                        max: layout.max_editor,
                    },
                    this,
                    cx,
                ));
                let mut dock = div()
                    .h(px(layout.editor))
                    .flex_shrink_0()
                    .flex()
                    .overflow_hidden();
                let dock_mode = if piano && mixer {
                    DockMode::Split
                } else if piano {
                    DockMode::Piano
                } else {
                    DockMode::Mixer
                };
                match dock_mode {
                    DockMode::Piano => {
                        dock = dock
                            .child(island(t, crate::piano::view::view(this, width, cx)).flex_1())
                    }
                    DockMode::Mixer => {
                        dock = dock.child(
                            island(t, crate::mixer::view::view(this, layout.editor, width, cx))
                                .flex_1(),
                        )
                    }
                    DockMode::Split => {
                        dock = dock.child(
                            div()
                                .h(px(layout.editor))
                                .flex_shrink_0()
                                .flex()
                                .overflow_hidden()
                                .child(
                                    island(t, crate::piano::view::view(this, layout.piano, cx))
                                        .w(px(layout.piano))
                                        .flex_shrink_0()
                                        .min_w_0()
                                        .h_full(),
                                )
                                .child(divider(
                                    "editor-width-divider",
                                    Axis::Horizontal,
                                    Resize::Split {
                                        width,
                                        piano: layout.piano,
                                    },
                                    this,
                                    cx,
                                ))
                                .child(
                                    island(
                                        t,
                                        crate::mixer::view::view(
                                            this,
                                            layout.editor,
                                            layout.mixer,
                                            cx,
                                        ),
                                    )
                                    .flex_1()
                                    .min_w_0()
                                    .h_full(),
                                ),
                        )
                    }
                }
                content = content.child(dock);
            }
        }
        EditorMode::Piano => {
            content = content.child(
                island(t, crate::piano::view::view(this, width, cx))
                    .flex_1()
                    .min_h_0(),
            )
        }
        EditorMode::Mixer => {
            content = content.child(
                island(t, crate::mixer::view::view(this, layout.height, width, cx))
                    .flex_1()
                    .min_h_0(),
            )
        }
    }
    if this.show_scopes {
        content = content.child(divider(
            "analysis-height-divider",
            Axis::Vertical,
            Resize::Scopes {
                height: layout.scopes,
                max: height * 0.35,
            },
            this,
            cx,
        ));
    }
    content
        .when(this.show_scopes, |d| {
            d.child(
                div()
                    .id("analysis-disclosure")
                    .h(px(ANALYSIS_BAR))
                    .flex_shrink_0()
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_3()
                    .border_t_1()
                    .border_color(rgb(t.border))
                    .bg(rgb(t.panel))
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(t.muted))
                    .cursor_pointer()
                    .child(if this.show_scopes { "⌄" } else { "›" })
                    .child("Analysis")
                    .child(
                        div()
                            .text_color(crate::app::preview::alpha(t.muted, 0.8))
                            .child("Waveform / Spectrum / Stereo"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_scopes = !this.show_scopes;
                        cx.notify();
                    })),
            )
        })
        .when(this.show_scopes, |d| {
            d.child(crate::app::scopes::view(this, layout.scopes))
        })
}

/// A docked editor fills its island from edge to edge.
fn island(t: crate::ui::theme::Theme, content: impl IntoElement) -> Div {
    t.island()
        .child(
            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .flex()
                .overflow_hidden()
                .child(content),
        )
        .child(t.rim())
}
