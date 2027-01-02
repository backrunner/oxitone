//! Document toolbar, source explorer, conflict choice and live editor.
use crate::ui::tokens::font;
use crate::{
    app::preview::Preview,
    document::code::theme::{editor_background, MONO_FONT},
    ui::icons::Icon,
    ui::notice::Tone,
};
use gpui::{prelude::*, *};
use gpui_component::input::Editor;

impl Preview {
    /// Editor sync state for the panel chip; Document states take priority.
    fn code_state(&self) -> (&'static str, u32) {
        let t = self.theme;
        let view = self.document.view.as_ref();
        if self.code.conflict.is_some() || view.is_some_and(|v| v.status == "conflict") {
            ("Conflict", t.danger)
        } else if view.is_some_and(|v| v.status == "invalid") {
            ("Invalid code", t.danger)
        } else if view.is_some_and(|v| v.saving) {
            ("Saving", t.gold)
        } else if view.is_some_and(|v| v.status == "building") || self.code_commands_pending() {
            ("Syncing", t.gold)
        } else if self.code.dirty {
            if self.code.request.is_some() {
                ("Syncing", t.gold)
            } else {
                ("Editing", t.gold)
            }
        } else if view.is_some_and(|v| v.modified) {
            ("Unsaved", t.gold)
        } else {
            ("Saved", t.accent)
        }
    }
}

pub fn view(this: &mut Preview, width: f32, cx: &mut Context<Preview>) -> impl IntoElement {
    let t = this.theme;
    if let Some(doc) = this.document.view.as_ref() {
        this.code.tree.sync(doc, this.code.file.as_deref(), width);
    }
    let add_bounds = this.code.add_bounds.clone();
    let (state, color) = this.code_state();
    let header = div()
        .h(px(38.))
        .flex_shrink_0()
        .px_2()
        .flex()
        .items_center()
        .gap(px(if width < 480. { 3. } else { 7. }))
        .bg(rgb(t.panel))
        .border_b_1()
        .border_color(rgb(t.border))
        .child(super::tree::toggle(this, cx))
        .child(super::tabs::view(this, cx))
        .child(
            t.ghost("code-add-file", "+")
                .relative()
                .child(
                    canvas(move |area, _, _| add_bounds.set(area), |_, _, _, _| {})
                        .absolute()
                        .size_full(),
                )
                .h(px(22.))
                .px(px(6.))
                .text_size(px(font::SMALL))
                .flex_shrink_0()
                .tooltip(move |_, cx| crate::ui::controls::tip(t, "New TypeScript module", cx))
                .on_click(cx.listener(|this, _, _, cx| this.create_code_module(cx))),
        )
        .children(super::deletion::button(this, cx))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .flex_shrink_0()
                .text_size(px(font::CAPTION))
                .text_color(rgb(t.muted))
                .child(div().size(px(7.)).rounded_full().bg(rgb(color)))
                .when(width >= 390. || state != "Saved", |d| d.child(state)),
        )
        .child(
            t.button("code-save", "Save")
                .h(px(24.))
                .opacity(if this.source_ready() || this.code.dirty {
                    1.
                } else {
                    0.45
                })
                .tooltip(move |_, cx| crate::ui::controls::tip(t, "Save · ⌘S", cx))
                .on_click(cx.listener(|this, _, _, cx| this.save_with_code(cx))),
        )
        .child(
            t.icon_button("code-close", Icon::Close, "Close code editor")
                .size(px(24.))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.toggle_code(window, cx);
                })),
        );
    let mut panel = div()
        .id("code-panel")
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(rgb(editor_background(t)))
        .border_l_1()
        .border_color(rgb(t.border))
        .child(header);
    if let Some(conflict) = &this.code.conflict {
        let (message, detail, keep, use_remote) = match conflict {
            super::sync::Conflict::Removed => (
                "This module was removed while you were typing",
                "Recreate it with your text or accept the deletion.",
                "Recreate module",
                "Accept deletion",
            ),
            super::sync::Conflict::Changed(_) => (
                "This file changed in the DAW while you were editing",
                "Keep your text to replace the DAW change, or load the DAW version.",
                "Keep mine",
                "Use DAW version",
            ),
        };
        panel = panel.child(
            div().p_2().flex_shrink_0().child(
                t.notice(Tone::Warning, message, detail, 2, &[]).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .flex_shrink_0()
                        .child(
                            t.primary("code-keep", keep)
                                .h(px(24.))
                                .on_click(cx.listener(|this, _, _, cx| this.keep_code(cx))),
                        )
                        .child(t.button("code-use-daw", use_remote).h(px(24.)).on_click(
                            cx.listener(|this, _, window, cx| this.use_document_code(window, cx)),
                        )),
                ),
            ),
        );
    } else if let Some(notice) = super::deletion::notice(this, cx) {
        panel = panel.child(div().p_2().flex_shrink_0().child(notice));
    }
    let editor = match &this.code.input {
        Some(input) => div().flex_1().min_w_0().h_full().child(
            Editor::new(input)
                .appearance(false)
                .h_full()
                .font_family(MONO_FONT)
                .text_size(px(font::BODY)),
        ),
        None => div().flex_1().p_4().child(
            div()
                .text_size(px(font::SMALL))
                .text_color(rgb(t.muted))
                .child("Waiting for project source…"),
        ),
    };
    panel.child(super::tree::body(this, width, editor, cx))
}
