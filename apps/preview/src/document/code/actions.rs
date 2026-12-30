//! Buffer actions and the ordered commands that depend on the pending text.
use crate::{
    app::preview::Preview,
    document::code::position::apply_document_text,
    document::code::sync::{Conflict, FileSync},
    document::wire::DocumentOperation,
    engine::model::Diagnostic,
};
use gpui::*;

impl Preview {
    pub fn code_commands_pending(&self) -> bool {
        self.code.flush_pending || !self.code.commands.is_empty()
    }

    pub(crate) fn closing_code_request(&self) -> Option<&String> {
        let request = self.code.request.as_ref()?;
        (self.code.commands.is_empty() && self.document.pending.as_ref() == Some(request))
            .then_some(request)
    }

    pub fn observe_code_response(&mut self, request: &str, accepted: bool) {
        if self.code.request.as_deref() == Some(request) {
            self.code.request = None;
            self.code.seen = None;
            if accepted {
                self.code.sync.accepted();
            } else {
                self.code.sync.rejected();
            }
        }
        if self
            .code
            .creating
            .as_ref()
            .is_some_and(|(id, _)| id == request)
        {
            let (_, path) = self.code.creating.take().unwrap();
            if accepted && self.code.next_file.is_none() {
                self.code.next_file = Some(path);
            }
        }
        if !accepted {
            self.code.commands.clear();
            self.code.next_file = None;
        }
    }

    pub fn save_with_code(&mut self, cx: &mut Context<Self>) {
        self.after_code(DocumentOperation::Save, cx);
    }

    /// Save, copy, file creation and project history must account for input from the
    /// current key event, even if the editor's Change notification hasn't run yet.
    pub fn after_code(&mut self, operation: DocumentOperation, cx: &mut Context<Self>) {
        if self.document.view.is_none() {
            return;
        }
        self.refresh_code_dirty(cx);
        if self.code.conflict.is_some() {
            self.document.show_code = true;
        } else if matches!(operation, DocumentOperation::Save)
            && matches!(self.code.commands.back(), Some(DocumentOperation::Save))
        {
            self.flush_code(cx);
        } else if self.code.commands.len() >= 8 {
            self.document.error = Some(Diagnostic {
                code: "SourceChanged".into(),
                message: "Finish the pending editor commands before trying again.".into(),
                path: None,
            });
        } else {
            self.code.commands.push_back(operation);
            self.advance_code_commands(cx);
        }
        cx.notify();
    }

    pub(super) fn advance_code_commands(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.document.view.as_ref() else {
            return;
        };
        if self.code.conflict.is_some() || view.status == "closed" {
            self.code.commands.clear();
            self.code.next_file = None;
            self.code.flush_pending = false;
            return;
        }
        if self.document.pending.is_some() || view.saving || view.status == "building" {
            return;
        }
        if self.code.dirty {
            if self.code.flush_pending
                || !self.code.commands.is_empty()
                || self.code.next_file.is_some()
            {
                let closing = self.code.flush_pending && self.close.saving();
                self.flush_code(cx);
                if closing {
                    if let (Some(request), Some(view)) = (&self.code.request, &self.document.view) {
                        self.close.follow_queued_code(request, view);
                    }
                }
            }
            return;
        }
        self.code.flush_pending = false;
        if matches!(view.status.as_str(), "invalid" | "conflict") {
            // Do not replay Save or arrangement creation on a later repair. A
            // queued Undo or new source module can itself repair this revision.
            let before = self.code.commands.len();
            self.code.commands.retain(|operation| {
                !matches!(
                    operation,
                    DocumentOperation::Save
                        | DocumentOperation::SaveCopy { .. }
                        | DocumentOperation::Project { .. }
                )
            });
            if self.code.commands.len() < before && view.status == "invalid" {
                self.document.show_code = true;
            }
        }
        let Some(command) = self.code.commands.front() else {
            return;
        };
        if !self.document_operation_ready(command) {
            return;
        }
        let operation = self.code.commands.pop_front().unwrap();
        let creating = match &operation {
            DocumentOperation::CreateFile { file_name, .. } => Some(file_name.clone()),
            _ => None,
        };
        self.document_request(operation);
        if let Some(path) = creating {
            self.code.creating = self.document.pending.clone().map(|id| (id, path));
        }
    }

    fn current_code_conflict(&self) -> bool {
        self.code.conflict.is_some()
            && self
                .document
                .view
                .as_ref()
                .is_some_and(|v| self.code.seen == Some(v.revision) && v.status != "closed")
    }

    pub fn keep_code(&mut self, cx: &mut Context<Self>) {
        if !self.current_code_conflict() || self.document.pending.is_some() {
            return;
        }
        self.code.review_reconnect = false;
        match self.code.conflict.as_ref().unwrap() {
            Conflict::Changed(remote) => {
                self.code.sync.keep_local(remote);
                self.code.conflict = None;
                self.refresh_code_dirty(cx);
                self.flush_code(cx);
            }
            Conflict::Removed => {
                let Some(local) = self.code_local(cx) else {
                    return;
                };
                let operation = DocumentOperation::CreateFile {
                    file_name: self.code.file.clone().unwrap(),
                    text: local.clone(),
                };
                if !self.document_operation_ready(&operation) {
                    return;
                }
                self.document_request(operation);
                if let Some(id) = self.document.pending.clone() {
                    self.code.request = Some(id);
                    self.code.sync.submit(&local);
                }
            }
        }
        cx.notify();
    }

    pub fn use_document_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.current_code_conflict() || self.document.pending.is_some() {
            return;
        }
        self.code.review_reconnect = false;
        match self.code.conflict.take().unwrap() {
            Conflict::Changed(remote) => {
                let local = self.code_local(cx).unwrap();
                self.code.sync = FileSync::new(&remote);
                apply_document_text(
                    self.code.input.as_ref().unwrap(),
                    &local,
                    &remote,
                    window,
                    cx,
                );
            }
            Conflict::Removed => {
                self.code.input = None;
                self.code.file = None;
                self.code.seen = None;
            }
        }
        self.refresh_code_dirty(cx);
        cx.notify();
    }

    pub fn toggle_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.code.deleting = None;
        if self.document.view.is_none() {
            return;
        }
        if self.document.show_code {
            self.refresh_code_dirty(cx);
            self.flush_code(cx);
            self.document.show_code = false;
            self.code.tree.stop_search();
            self.code.tree.drawer = false;
            self.code.focus_pending = false;
            self.workspace_focus.focus(window, cx);
        } else {
            self.document.show_code = true;
            self.code.focus_pending = true;
        }
        cx.notify();
    }

    pub fn select_code_file(&mut self, path: String, cx: &mut Context<Self>) {
        self.code.deleting = None;
        self.code.tree.activating();
        if self.code.conflict.is_some() {
            return;
        }
        self.refresh_code_dirty(cx);
        self.code.next_file = Some(path);
        if self.code.dirty {
            self.flush_code(cx);
        }
        cx.notify();
    }
}
