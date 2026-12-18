//! User commands on the embedded editor: save, conflict choices, open/close and file switch.
use crate::{
    app::preview::Preview,
    document::code::sync::{minimal_edit, FileSync},
    document::wire::DocumentOperation,
};
use gpui::*;

impl Preview {
    /// Document response hook: a rejected `code` request is retried with the next flush.
    pub fn observe_code_response(&mut self, request: &str, accepted: bool) {
        if self.code.request.as_deref() == Some(request) {
            self.code.request = None;
            self.code.rejected |= !accepted;
        }
    }

    /// Save after any pending editor text is accepted.
    pub fn save_with_code(&mut self, cx: &mut Context<Self>) {
        self.submit_save(DocumentOperation::Save, cx);
    }

    pub fn submit_save(&mut self, operation: DocumentOperation, cx: &mut Context<Self>) {
        if self.code_open() && self.code.dirty {
            self.code.save_after_sync = Some(operation);
            self.flush_code(cx);
        } else {
            self.document_request(operation);
        }
        cx.notify();
    }

    pub fn keep_code(&mut self, cx: &mut Context<Self>) {
        let (Some(remote), Some(path)) = (self.code.conflict.take(), self.code.file.clone()) else {
            return;
        };
        if let Some(sync) = self.code.files.get_mut(&path) {
            sync.keep_local(&remote);
        }
        self.flush_code(cx);
    }

    pub fn use_document_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(remote), Some(path), Some(input)) = (
            self.code.conflict.take(),
            self.code.file.clone(),
            self.code.input.clone(),
        ) else {
            return;
        };
        let local = input.read(cx).value().to_string();
        if let Some(sync) = self.code.files.get_mut(&path) {
            *sync = FileSync::new(&remote);
        }
        if let Some((range, text)) = minimal_edit(&local, &remote) {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(Some(range), &text, window, cx)
            });
        }
        self.refresh_code_dirty(cx);
        cx.notify();
    }

    /// ⌘E / titlebar: open and focus the editor, or flush and close it.
    pub fn toggle_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.document.view.is_none() {
            return;
        }
        if self.document.show_code {
            self.flush_code(cx);
            self.document.show_code = false;
            self.workspace_focus.focus(window, cx);
        } else {
            self.document.show_code = true;
            match &self.code.input {
                Some(input) => input.update(cx, |state, cx| state.focus(window, cx)),
                None => self.code.focus_pending = true,
            }
        }
        cx.notify();
    }

    /// Switch files once the current buffer is synced; otherwise flush it first.
    pub fn select_code_file(&mut self, path: String, cx: &mut Context<Self>) {
        if self.code.file.as_deref() == Some(path.as_str()) {
            return;
        }
        if self.code.dirty {
            self.flush_code(cx);
            return;
        }
        self.code.file = Some(path);
        self.code.input = None;
        self.code.seen = None;
        cx.notify();
    }
}
