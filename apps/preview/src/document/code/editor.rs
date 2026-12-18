//! Embedded code editor: one gpui-component buffer for the selected source file, kept
//! in step with the Document draft through `code` operations. It never writes files;
//! Save, Undo and conflicts stay with the Document Service.
use crate::{
    app::preview::Preview,
    document::code::sync::{minimal_edit, FileSync, Remote},
    document::code::theme::LANGUAGE,
    document::wire::DocumentOperation,
};
use gpui::*;
use gpui_component::input::{EditorState, InputEvent};
use std::{collections::HashMap, time::Duration};

const DEBOUNCE: Duration = Duration::from_millis(350);

pub struct CodeEditor {
    pub input: Option<Entity<EditorState>>,
    pub file: Option<String>,
    pub files: HashMap<String, FileSync>,
    /// Remote text that conflicts with unsynced editor text, awaiting a choice.
    pub conflict: Option<String>,
    /// Document request carrying the latest `code` submission.
    pub request: Option<String>,
    pub rejected: bool,
    /// Editor text differs from the accepted Document draft.
    pub dirty: bool,
    pub save_after_sync: Option<DocumentOperation>,
    /// Focus the buffer once it exists (⌘E / toolbar open).
    pub focus_pending: bool,
    pub width: f32,
    generation: u64,
    /// Document revision last reconciled into the buffer.
    pub(crate) seen: Option<u64>,
    _subscription: Option<Subscription>,
}

impl Default for CodeEditor {
    fn default() -> Self {
        Self {
            input: None,
            file: None,
            files: HashMap::new(),
            conflict: None,
            request: None,
            rejected: false,
            dirty: false,
            save_after_sync: None,
            focus_pending: false,
            width: 520.,
            generation: 0,
            seen: None,
            _subscription: None,
        }
    }
}

impl Preview {
    pub fn code_open(&self) -> bool {
        self.document.show_code && self.document.view.is_some()
    }

    pub fn code_focused(&self, window: &Window, cx: &App) -> bool {
        self.code_open()
            && self
                .code
                .input
                .as_ref()
                .is_some_and(|input| input.read(cx).focus_handle(cx).contains_focused(window, cx))
    }

    fn code_local(&self, cx: &App) -> Option<String> {
        Some(self.code.input.as_ref()?.read(cx).value().to_string())
    }

    /// Create the buffer lazily and reconcile it with the latest Document view.
    pub fn sync_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.code_open() {
            return;
        }
        if self.code.rejected
            || self.code.conflict.is_some()
            || self
                .document
                .view
                .as_ref()
                .is_some_and(|v| matches!(v.status.as_str(), "invalid" | "conflict"))
        {
            self.code.save_after_sync = None;
        } else if !self.code.dirty && self.document_ready() {
            if let Some(operation) = self.code.save_after_sync.take() {
                self.document_request(operation);
            }
        }
        let revision = self.document.view.as_ref().map(|v| v.revision);
        if self.code.input.is_some() && self.code.seen == revision && !self.code.rejected {
            return;
        }
        self.code.seen = revision;
        let files: Vec<(String, String)> = self
            .document
            .view
            .as_ref()
            .map(|v| {
                v.files
                    .iter()
                    .map(|f| (f.path.clone(), f.text.clone()))
                    .collect()
            })
            .unwrap_or_default();
        if files.is_empty() {
            return;
        }
        if !self
            .code
            .file
            .as_ref()
            .is_some_and(|f| files.iter().any(|(p, _)| p == f))
        {
            // Open where the selected Pattern is written, else the project entry.
            let entry = self.document.view.as_ref().and_then(|v| v.entry.clone());
            let file = [self.pattern_site().map(|s| s.file_name.clone()), entry]
                .into_iter()
                .flatten()
                .find(|f| files.iter().any(|(p, _)| p == f))
                .unwrap_or_else(|| files[0].0.clone());
            self.code.file = Some(file);
            self.code.input = None;
        }
        let path = self.code.file.clone().unwrap();
        let remote = files.iter().find(|(p, _)| *p == path).unwrap().1.clone();
        for (other, text) in files.iter().filter(|(p, _)| *p != path) {
            self.code.files.insert(other.clone(), FileSync::new(text));
        }
        let Some(input) = self.code.input.clone() else {
            self.open_code_buffer(&path, &remote, window, cx);
            if std::mem::take(&mut self.code.focus_pending) {
                if let Some(input) = &self.code.input {
                    input.update(cx, |state, cx| state.focus(window, cx));
                }
            }
            return;
        };
        if std::mem::take(&mut self.code.rejected) {
            if let Some(sync) = self.code.files.get_mut(&path) {
                sync.rejected();
            }
        }
        let local = input.read(cx).value().to_string();
        let sync = self
            .code
            .files
            .entry(path)
            .or_insert_with(|| FileSync::new(&remote));
        match sync.observe(&local, &remote) {
            Remote::Adopt => {
                self.code.conflict = None;
                if let Some((range, text)) = minimal_edit(&local, &remote) {
                    input.update(cx, |state, cx| {
                        state.replace_text_in_range(Some(range), &text, window, cx)
                    });
                }
            }
            Remote::Conflict => self.code.conflict = Some(remote),
            Remote::Converged => self.code.conflict = None,
            Remote::Unchanged => {}
        }
        self.refresh_code_dirty(cx);
    }

    /// Editor text differs from the accepted Document draft (unsent or unconfirmed).
    pub(crate) fn refresh_code_dirty(&mut self, cx: &App) {
        let synced = self
            .code_local(cx)
            .zip(self.code.file.as_ref().and_then(|f| self.code.files.get(f)))
            .is_none_or(|(local, sync)| sync.synced(&local));
        self.code.dirty = !synced;
    }

    fn open_code_buffer(
        &mut self,
        path: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(LANGUAGE)
                .line_number(true)
                .default_value(text.to_owned())
        });
        self.code._subscription =
            Some(
                cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        // Remote text applied to the buffer also emits Change; compare.
                        this.refresh_code_dirty(cx);
                        if this.code.dirty {
                            this.schedule_code_flush(cx);
                        }
                        cx.notify();
                    }
                }),
            );
        self.code.files.insert(path.to_owned(), FileSync::new(text));
        self.code.input = Some(input);
        self.code.conflict = None;
        self.code.dirty = false;
    }

    pub fn schedule_code_flush(&mut self, cx: &mut Context<Self>) {
        self.code.generation += 1;
        let generation = self.code.generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let _ = this.update(cx, |this, cx| {
                if this.code.generation == generation {
                    this.flush_code(cx);
                }
            });
        })
        .detach();
    }

    /// Submit unsynced editor text as one Document `code` operation when the document is free.
    pub fn flush_code(&mut self, cx: &mut Context<Self>) {
        let (Some(path), Some(local)) = (self.code.file.clone(), self.code_local(cx)) else {
            return;
        };
        if self.code.conflict.is_some()
            || !self
                .code
                .files
                .get(&path)
                .is_some_and(|s| s.needs_submit(&local))
        {
            return;
        }
        let operation = DocumentOperation::Code {
            file_name: path.clone(),
            text: local.clone(),
        };
        if !self.document_operation_ready(&operation) {
            if self
                .document
                .view
                .as_ref()
                .is_some_and(|v| v.status != "closed")
            {
                self.schedule_code_flush(cx);
            }
            return;
        }
        self.document_request(operation);
        if let Some(request) = self.document.pending.clone() {
            self.code.request = Some(request);
            if let Some(sync) = self.code.files.get_mut(&path) {
                sync.submit(&local);
            }
        }
        cx.notify();
    }
}
