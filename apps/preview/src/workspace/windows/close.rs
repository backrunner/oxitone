//! Main-window close review. Musical writes still go through the Document Service.
use crate::{
    app::preview::{alpha, Preview},
    document::wire::DocumentOperation,
};
use gpui::{prelude::*, *};

impl Preview {
    pub fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.refresh_code_dirty(cx);
        if self.code.dirty {
            self.flush_code(cx);
        }
        if self.code.conflict.is_some() {
            self.document.show_code = true;
        }
        let unfinished = self.close_busy()
            || self.code.dirty
            || self.document.view.as_ref().is_some_and(|v| v.modified);
        if !unfinished {
            cx.defer(|cx| cx.quit());
            return true;
        }
        self.close.open = true;
        self.document.export.open = false;
        self.document.export.finish_path_edit();
        self.show_shortcuts = false;
        self.show_about = false;
        self.pattern_picker.selected = None;
        self.view_menu.selected = None;
        crate::app::pointer_capture::cancel(self);
        self.workspace_focus.focus(window, cx);
        cx.notify();
        false
    }
    fn can_save_and_close(&self) -> bool {
        self.close.open
            && !self.close.saving()
            && self.code.conflict.is_none()
            && ((self.source_ready() && !self.code_commands_pending())
                || (self.closing_code_request().is_some()
                    && self.document.view.as_ref().is_some_and(|view| {
                        !matches!(view.status.as_str(), "conflict" | "closed")
                    })))
    }

    pub fn save_and_close(&mut self, cx: &mut Context<Self>) {
        if !self.can_save_and_close() {
            return;
        }
        if let (Some(request), Some(view)) = (&self.code.request, &self.document.view) {
            self.close.wait_for_code(request.clone(), view);
            cx.notify();
            return;
        }
        self.document_request(DocumentOperation::Save);
        if let (Some(request), Some(view)) = (&self.document.pending, &self.document.view) {
            self.close.begin_save(request.clone(), view);
        } else {
            self.close.error = Some("The document service is unavailable.".into());
        }
        cx.notify();
    }
    pub fn close_busy(&self) -> bool {
        self.close.saving()
            || self.code_commands_pending()
            || self.document.pending.is_some()
            || self
                .document
                .view
                .as_ref()
                .is_some_and(|v| v.saving || v.status == "building")
    }
    pub fn modal_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if self.close.open {
            if key.key == "escape" {
                self.close.cancel();
                self.workspace_focus.focus(window, cx);
            } else if key.key == "enter" && !event.is_held {
                self.save_and_close(cx);
            }
            cx.stop_propagation();
            cx.notify();
        } else if self.show_shortcuts {
            if key.key == "escape" || key.key == "?" || (key.key == "/" && key.modifiers.shift) {
                self.show_shortcuts = false;
                self.workspace_focus.focus(window, cx);
            }
            cx.stop_propagation();
            cx.notify();
        } else if self.show_about {
            if matches!(key.key.as_str(), "escape" | "enter") {
                self.show_about = false;
                self.workspace_focus.focus(window, cx);
            }
            cx.stop_propagation();
            cx.notify();
        } else if self.document.export.open {
            if self.export_path_key(event, window, cx) {
                return;
            }
            if key.key == "escape" && !self.document.export.running {
                self.document.export.open = false;
                self.workspace_focus.focus(window, cx);
            }
            cx.stop_propagation();
            cx.notify();
        } else if key.key == "q"
            && key.modifiers.platform
            && !key.modifiers.alt
            && !key.modifiers.shift
        {
            if !event.is_held {
                self.request_close(window, cx);
            }
            cx.stop_propagation();
        } else if self.palette.open {
            self.palette_key(event, window, cx);
            cx.stop_propagation();
        } else if key.key == "k"
            && (key.modifiers.platform || key.modifiers.control)
            && !key.modifiers.alt
            && !key.modifiers.shift
            && self.project.is_some()
        {
            if !event.is_held {
                self.open_palette(window, cx);
            }
            cx.stop_propagation();
        } else if self.view_menu.selected.is_some() {
            self.view_menu_key(event, window, cx);
        } else if self.pattern_picker.selected.is_some() {
            self.pattern_picker_key(event, window, cx);
        } else if self.desktop_key(event, cx) {
            cx.stop_propagation();
        } else if (key.modifiers.platform || key.modifiers.control)
            && key.modifiers.shift
            && !key.modifiers.alt
            && key.key == "s"
        {
            // The editor and plugin search fields can consume key-down events before bubbling.
            if !event.is_held {
                self.prompt_save_copy(cx);
            }
            cx.stop_propagation();
        }
    }
    pub fn close_review(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let busy = self.close_busy();
        let archive = self
            .document
            .view
            .as_ref()
            .is_some_and(|v| v.archive_path.is_some());
        let message = if let Some(error) = &self.close.error {
            format!("Couldn’t save and close. Your draft is still open. {error}")
        } else if self.close.saving() && archive {
            "Saving the .oxi project…".into()
        } else if self.close.saving() {
            "Saving your TypeScript files…".into()
        } else if busy && self.can_save_and_close() {
            "Save and close will finish after your latest code is checked.".into()
        } else if busy {
            "Wait for the current operation to finish, or cancel to keep working.".into()
        } else if !self.source_ready() {
            "The draft has errors or conflicts. Return to the project to resolve them, or close without saving.".into()
        } else if archive {
            "Save your changes to the .oxi project before closing?".into()
        } else {
            "Save your changes to the project’s TypeScript files before closing.".into()
        };
        div()
            .id("close-review-overlay")
            .absolute()
            .inset_0()
            .bg(alpha(0, 0.45))
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .child(
                t.dialog()
                    .w(px(500.))
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(t.dialog_title("Save changes before closing?"))
                    .child(
                        div()
                            .text_size(px(crate::ui::tokens::font::TITLE))
                            .text_color(rgb(t.muted))
                            .child(message),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                t.button("close-discard", "Close without saving")
                                    .opacity(if busy { 0.4 } else { 1. })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.close_busy() {
                                            cx.quit();
                                        }
                                    })),
                            )
                            .child(div().flex_1())
                            .child(t.button("close-cancel", "Cancel").on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.close.cancel();
                                    this.workspace_focus.focus(window, cx);
                                    cx.notify();
                                },
                            )))
                            .child(
                                t.primary("close-save", "Save & close")
                                    .opacity(if self.can_save_and_close() { 1. } else { 0.4 })
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.save_and_close(cx)),
                                    ),
                            ),
                    ),
            )
    }
}
