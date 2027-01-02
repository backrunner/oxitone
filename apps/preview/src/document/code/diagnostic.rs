//! Source diagnostics belong to the published draft, never to newer local keystrokes.
use super::tabs::relative;
use crate::{app::preview::Preview, document::wire::DocumentDiagnostic};
use gpui::{Context, Window};

impl DocumentDiagnostic {
    pub(crate) fn display_message(&self, root: &str) -> String {
        let Some(location) = &self.location else {
            return self.message.clone();
        };
        let path = relative(&location.file, root);
        format!(
            "{path}:{}:{} · {}",
            location.line, location.column, self.message
        )
    }
}

impl Preview {
    pub(super) fn code_diagnostic(&self) -> Option<&DocumentDiagnostic> {
        let revision = self.document.view.as_ref()?.revision;
        self.draft_error()
            .filter(|_| self.code.seen == Some(revision))
    }

    /// The draft's own error, which stays available while the Code panel is closed.
    fn draft_error(&self) -> Option<&DocumentDiagnostic> {
        let doc = self.document.view.as_ref()?;
        if doc.status != "invalid"
            || self.code.dirty
            || self.code.next_file.is_some()
            || self.code.request.is_some()
            || self.code_commands_pending()
        {
            return None;
        }
        doc.diagnostic.as_ref()
    }

    /// Whether `message` is the draft error and points at a line in the source.
    pub(crate) fn locates_code_error(&self, message: &str) -> bool {
        self.document
            .view
            .as_ref()
            .zip(self.draft_error())
            .is_some_and(|(doc, error)| {
                error.location.is_some() && error.display_message(&doc.project_root) == message
            })
    }

    /// Open Code, at the line of the error when there is one.
    pub(crate) fn show_code_error(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.document.view.is_none() || self.close.open {
            return;
        }
        self.document.show_code = true;
        self.code.focus_pending = true;
        self.sync_code(window, cx);
        cx.notify();
        self.refresh_code_dirty(cx);
        if self.document.pending.is_some() {
            return;
        }
        let Some(location) = self.code_diagnostic().and_then(|d| d.location.clone()) else {
            return;
        };
        let Some(file) = self
            .document
            .view
            .as_ref()
            .and_then(|doc| doc.files.iter().find(|file| file.path == location.file))
        else {
            return;
        };
        let Some(offset) = byte_offset(&file.text, location.line, location.column) else {
            return;
        };
        self.select_code_file(location.file.clone(), cx);
        self.sync_code(window, cx);
        if self.code.file.as_ref() == Some(&location.file) {
            if let Some(input) = &self.code.input {
                input.update(cx, |state, cx| {
                    state.set_selected_range(offset..offset, cx);
                    state.focus(window, cx);
                });
            }
        }
    }
}

/// TypeScript counts one-based UTF-16 columns. GPUI selections take UTF-8 byte offsets.
fn byte_offset(text: &str, line: usize, column: usize) -> Option<usize> {
    let (mut row, mut col) = (1, 1);
    let mut chars = text.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if (row, col) == (line, column) {
            return Some(index);
        }
        if matches!(ch, '\r' | '\n' | '\u{2028}' | '\u{2029}') {
            if ch == '\r' {
                chars.next_if(|(_, next)| *next == '\n');
            }
            row += 1;
            col = 1;
        } else {
            col += ch.len_utf16();
        }
    }
    ((row, col) == (line, column)).then_some(text.len())
}

#[cfg(test)]
#[path = "../../../tests/unit/document/code/diagnostic.rs"]
mod tests;
