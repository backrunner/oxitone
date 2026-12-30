//! One live GPUI buffer. Reconcile it even when the panel is hidden. Other files
//! stay in the Document view until selected, without a second project-sized copy.
pub use super::state::CodeEditor;
use crate::{
    app::preview::Preview,
    document::code::position::{apply_document_text, Position},
    document::code::sync::{Conflict, FileSync, Remote},
    document::code::theme::LANGUAGE,
    document::wire::DocumentOperation,
};
use gpui::*;
use gpui_component::input::{EditorState, InputEvent};
use std::time::Duration;

const DEBOUNCE: Duration = Duration::from_millis(350);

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

    pub(super) fn code_local(&self, cx: &App) -> Option<String> {
        Some(self.code.input.as_ref()?.read(cx).value().to_string())
    }

    pub fn sync_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.document.view.is_none() {
            return;
        }
        if self.code_open() || self.code.input.is_some() {
            self.reconcile_code(window, cx);
        }
        self.advance_code_commands(cx);
        if self.code.deleting.is_some() && !self.reviewing_module_deletion() {
            self.code.deleting = None;
        }
        if self.close.open && self.close.saving() {
            let ready = self.source_ready() && !self.code_commands_pending();
            if let Some(view) = &self.document.view {
                if self.close.take_code_save(view, ready) {
                    self.save_and_close(cx);
                }
            }
        }
        if self.code_open()
            && self.code.focus_pending
            && !self.close.open
            && !self.document.export.open
        {
            if let Some(input) = &self.code.input {
                self.code.focus_pending = false;
                input.update(cx, |state, cx| state.focus(window, cx));
            }
        }
    }

    fn reconcile_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = &self.document.view else {
            return;
        };
        let switching =
            self.code.next_file.is_some() && !self.code.dirty && self.code.request.is_none();
        if self.code.seen == Some(view.revision) && !switching {
            return;
        }
        let local = self.code_local(cx);
        let pending = self.code.conflict.is_some()
            || local
                .as_deref()
                .is_some_and(|text| !self.code.sync.synced(text));
        self.code.seen = Some(view.revision);
        let find = |path: &str| view.files.iter().find(|file| file.path == path);
        let current = self.code.file.as_deref().and_then(find);
        let requested = if switching && !pending && !self.code.review_reconnect {
            self.code.next_file.take().as_deref().and_then(find)
        } else {
            None
        };
        if current.is_none() && local.is_some() && (pending || self.code.review_reconnect) {
            self.code.dirty = true;
            // An external delete or another client's Undo must not unload unsent text.
            self.code.conflict = Some(Conflict::Removed);
            self.document.show_code = true;
            return;
        }
        let selected = requested
            .or(current)
            .or_else(|| self.pattern_site().and_then(|s| find(&s.file_name)))
            .or_else(|| view.entry.as_deref().and_then(find))
            .or_else(|| view.files.first());
        let Some(file) = selected else {
            self.code.input = None;
            self.code.file = None;
            self.code.subscription = None;
            return;
        };
        if self.code.input.is_none() || self.code.file.as_deref() != Some(&file.path) {
            let path = file.path.clone();
            let text = file.text.clone();
            self.code.focus_pending |= requested.is_some() && self.code_open();
            if let (Some(file), Some(input)) = (current, &self.code.input) {
                self.code
                    .positions
                    .insert(file.path.clone(), Position::capture(input.read(cx)));
            }
            self.open_code_buffer(path, text, window, cx);
            return;
        }
        let input = self.code.input.as_ref().unwrap();
        let local = local.unwrap();
        let remote = &file.text;
        let was_conflicted = self.code.conflict.is_some();
        self.code.conflict = None;
        let update = if self.code.review_reconnect && &local != remote {
            Remote::Conflict
        } else {
            self.code.review_reconnect = false;
            self.code.sync.observe(&local, remote)
        };
        match update {
            Remote::Adopt => apply_document_text(input, &local, remote, window, cx),
            Remote::Conflict => {
                self.code.conflict = Some(Conflict::Changed(remote.clone()));
                self.document.show_code = true;
            }
            Remote::Converged | Remote::Unchanged => {}
        }
        self.refresh_code_dirty(cx);
        if was_conflicted && self.code.conflict.is_none() && self.code.dirty {
            self.code.flush_pending = true;
        }
    }

    pub(crate) fn refresh_code_dirty(&mut self, cx: &App) {
        self.code.dirty = self.code.conflict.is_some()
            || self
                .code_local(cx)
                .is_some_and(|local| !self.code.sync.synced(&local));
    }

    fn open_code_buffer(
        &mut self,
        path: String,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.code.generation += 1;
        self.code.sync = FileSync::new(&text);
        let input = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(LANGUAGE)
                .line_number(true)
                .default_value(text)
        });
        self.code.subscription = Some(cx.subscribe_in(
            &input,
            window,
            |this, source, event: &InputEvent, window, cx| {
                if this.code.input.as_ref() != Some(&source)
                    || !matches!(event, InputEvent::Change | InputEvent::Blur)
                {
                    return;
                }
                this.refresh_code_dirty(cx);
                if this.code.dirty {
                    this.code.deleting = None;
                    // Focus can enter and leave in the same GPUI update. In that
                    // case Change can arrive after focus has left, without a Blur.
                    if matches!(event, InputEvent::Blur) || !this.code_focused(window, cx) {
                        this.flush_code(cx);
                    } else {
                        this.schedule_code_flush(cx);
                    }
                }
                cx.notify();
            },
        ));
        if let Some(position) = self.code.positions.remove(&path) {
            input.update(cx, |state, cx| position.restore(state, cx));
        }
        self.code.file = Some(path);
        self.code.input = Some(input);
        self.code.conflict = None;
        self.code.dirty = false;
        self.code.flush_pending = false;
    }

    fn schedule_code_flush(&mut self, cx: &mut Context<Self>) {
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

    /// A busy document resumes the send on its next view, without another debounce.
    pub fn flush_code(&mut self, cx: &mut Context<Self>) {
        self.code.flush_pending = false;
        let (Some(path), Some(local)) = (self.code.file.clone(), self.code_local(cx)) else {
            return;
        };
        if self.code.conflict.is_some() || !self.code.sync.needs_submit(&local) {
            return;
        }
        let operation = DocumentOperation::Code {
            file_name: path,
            text: local.clone(),
        };
        if !self.document_operation_ready(&operation)
            || self.code.seen != self.document.view.as_ref().map(|v| v.revision)
        {
            self.code.flush_pending = self
                .document
                .view
                .as_ref()
                .is_some_and(|v| v.status != "closed");
            return;
        }
        self.document_request(operation);
        if let Some(request) = self.document.pending.clone() {
            self.code.request = Some(request);
            self.code.sync.submit(&local);
            self.code.dirty = true;
        }
        cx.notify();
    }
}
