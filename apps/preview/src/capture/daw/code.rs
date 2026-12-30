//! Embedded editor round trip on the disposable smoke-daw fixture: real GPUI keystrokes
//! reach the code buffer (not transport shortcuts), sync to the Document draft, a DAW
//! tempo edit flows back into the buffer, and ⌘S saves from the editor.
use crate::{
    app::preview::Preview, document::project_edit::ProjectEdit, document::wire::DocumentOperation,
};
use gpui::*;

const TYPED: &str = "// typed in the DAW editor";

#[derive(Default)]
pub struct Smoke {
    stage: u8,
    file: String,
    revision: u64,
    files: super::file_tree::Smoke,
}

fn key(key: &str, text: Option<&str>) -> Keystroke {
    Keystroke {
        modifiers: Modifiers::none(),
        key: key.into(),
        key_char: text.map(Into::into),
    }
}

impl Smoke {
    pub fn complete(&self) -> bool {
        std::env::var_os("OXITONE_PREVIEW_CAPTURE_CODE").is_none() || self.files.complete()
    }

    pub fn step(&mut self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        if self.complete() {
            return;
        }
        if self.stage == 6 {
            self.files.step(view, window, cx);
            return;
        }
        match self.stage {
            0 => {
                if !view.read(cx).document_ready() {
                    return;
                }
                view.update(cx, |s, cx| {
                    s.document.patterns_open = false;
                    s.document.show_code = true;
                    cx.notify();
                });
            }
            1 => {
                let Some(input) = view.read(cx).code.input.clone() else {
                    return;
                };
                let s = view.read(cx);
                self.file = s.code.file.clone().unwrap();
                self.revision = s.document.view.as_ref().unwrap().revision;
                input.update(cx, |state, cx| state.focus(window, cx));
                window.dispatch_keystroke(Keystroke::parse("cmd-down").unwrap(), cx);
                window.dispatch_keystroke(key("enter", None), cx);
                for c in TYPED.chars() {
                    let name = if c == ' ' {
                        "space".to_string()
                    } else {
                        c.to_string()
                    };
                    window.dispatch_keystroke(key(&name, Some(&c.to_string())), cx);
                }
                let s = view.read(cx);
                assert!(
                    s.code_focused(window, cx),
                    "editor keeps focus while typing"
                );
                assert!(
                    !s.is_playing(),
                    "Space typed into code must not start playback"
                );
                // The Change event (and dirty flag) arrives when this update's effects flush.
                assert!(input.read(cx).value().ends_with(TYPED));
                s.workspace_focus.clone().focus(window, cx);
            }
            2 => {
                let s = view.read(cx);
                let document = s.document.view.as_ref().unwrap();
                assert!(!s.code_focused(window, cx));
                assert!(
                    s.code.request.is_some() || document.revision > self.revision,
                    "leaving Code should submit the input before the typing timer"
                );
                let synced = document
                    .files
                    .iter()
                    .any(|f| f.path == self.file && f.text.contains(TYPED));
                if !synced || s.code.dirty || !s.document_ready() {
                    return;
                }
                assert!(document.revision > self.revision && document.modified);
                self.revision = document.revision;
                view.update(cx, |s, cx| {
                    s.document_request(DocumentOperation::Project {
                        edit: ProjectEdit::Tempo { bpm: 133. },
                    });
                    cx.notify();
                });
            }
            3 => {
                let s = view.read(cx);
                let document = s.document.view.as_ref().unwrap();
                // The document reply can arrive between the last render and this step.
                // Wait for the editor panel to reconcile that exact revision.
                if document.revision <= self.revision
                    || !s.document_ready()
                    || s.code.seen != Some(document.revision)
                {
                    return;
                }
                let text = s.code.input.as_ref().unwrap().read(cx).value();
                assert!(
                    text.contains("133"),
                    "DAW tempo edit reaches the editor buffer (revision {}, dirty {}, conflict {})",
                    document.revision,
                    s.code.dirty,
                    s.code.conflict.is_some()
                );
                assert!(
                    text.contains(TYPED),
                    "editor text survives the adopted DAW edit"
                );
                assert!(s.code.conflict.is_none() && !s.code.dirty);
                let input = s.code.input.clone().unwrap();
                input.update(cx, |state, cx| state.focus(window, cx));
                assert!(view.read(cx).code_focused(window, cx));
                window.dispatch_keystroke(Keystroke::parse("cmd-s").unwrap(), cx);
            }
            4 => {
                let s = view.read(cx);
                let document = s.document.view.as_ref().unwrap();
                if document.saving || document.saved_revision != document.revision as i64 {
                    return;
                }
                assert!(!document.modified);
            }
            5 => {
                window.dispatch_keystroke(Keystroke::parse("cmd-e").unwrap(), cx);
                let s = view.read(cx);
                assert!(!s.document.show_code, "⌘E closes the editor from inside it");
                assert!(!s.code_focused(window, cx));
                eprintln!(
                    "Code editor smoke passed: keystrokes stay in the editor, code→Document sync, DAW tempo→editor, ⌘S save, ⌘E close"
                );
            }
            _ => return,
        }
        self.stage += 1;
    }
}
