//! Race an independently submitted document operation against unsent editor text.
use super::starter_input::{replace, text};
use crate::{
    app::preview::Preview,
    document::{code::sync::Conflict, wire::DocumentOperation},
};
use gpui::*;

const LOCAL: &str = "export const local = true;\n";
const LATER: &str = "export const later = true;\n";

#[derive(Default)]
pub(super) struct Smoke {
    stage: u8,
    saved: String,
    module: String,
}

impl Smoke {
    pub fn complete(&self) -> bool {
        self.stage == 10
    }

    pub fn step(&mut self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        let s = view.read(cx);
        let doc = s.document.view.as_ref().unwrap();
        if doc.saving || s.document.pending.is_some() || s.code.seen != Some(doc.revision) {
            return;
        }
        if !matches!(self.stage, 1 | 3 | 7 | 9)
            && (!s.document_ready() || s.code_commands_pending())
        {
            return;
        }
        let path = s.code.file.clone().unwrap();
        match self.stage {
            0 | 2 => {
                if self.stage == 0 {
                    if doc.modified || doc.saved_revision != doc.revision as i64 {
                        return;
                    }
                    self.saved = text(s, cx);
                }
                assert_eq!(text(s, cx), self.saved);
                let remote = self.saved.clone() + "// from the DAW\n";
                submit(
                    view,
                    DocumentOperation::Code {
                        file_name: path,
                        text: remote,
                    },
                    cx,
                );
                replace(
                    view,
                    &(self.saved.clone() + "// still typing\n"),
                    window,
                    cx,
                );
                view.update(cx, |s, cx| s.save_with_code(cx));
            }
            1 | 3 => {
                let Some(Conflict::Changed(remote)) = &s.code.conflict else {
                    return;
                };
                assert_eq!(remote, &(self.saved.clone() + "// from the DAW\n"));
                assert_eq!(text(s, cx), self.saved.clone() + "// still typing\n");
                assert!(s.code.dirty && doc.modified && !s.code_commands_pending());
                if self.stage == 1 {
                    view.update(cx, |s, cx| {
                        s.use_document_code(window, cx);
                        assert!(text(s, cx).ends_with("// from the DAW\n"));
                        s.after_code(DocumentOperation::Undo, cx);
                    });
                } else {
                    view.update(cx, |s, cx| s.keep_code(cx));
                }
            }
            4 => {
                assert!(
                    doc.modified,
                    "the earlier Save was cancelled by the conflict"
                );
                let draft = &doc
                    .files
                    .iter()
                    .find(|file| file.path == path)
                    .unwrap()
                    .text;
                assert_eq!(draft, &(self.saved.clone() + "// still typing\n"));
                view.update(cx, |s, cx| {
                    s.after_code(DocumentOperation::Undo, cx);
                    s.after_code(DocumentOperation::Undo, cx);
                });
            }
            5 => {
                assert_eq!(text(s, cx), self.saved);
                view.update(cx, |s, cx| s.create_code_module(cx));
            }
            6 | 8 => {
                if !path.ends_with("/src/part-2.ts") {
                    return;
                }
                if self.stage == 6 {
                    self.module = path.clone();
                } else {
                    assert_eq!(text(s, cx), LOCAL);
                    assert_eq!(
                        doc.files.iter().find(|f| f.path == path).unwrap().text,
                        LOCAL
                    );
                }
                let bin = s.code.delete_bounds.get();
                if bin.is_empty() {
                    return;
                }
                press(bin.center(), window, cx);
                view.update(cx, |s, cx| {
                    assert!(s.reviewing_module_deletion() && s.document.pending.is_none());
                    if self.stage == 6 {
                        s.cancel_module_deletion(cx);
                        s.confirm_module_deletion(cx);
                        assert!(s.document.pending.is_none());
                    } else {
                        s.confirm_module_deletion(cx);
                        assert!(s.document.pending.is_some());
                    }
                });
                if self.stage == 6 {
                    submit(view, DocumentOperation::DeleteFile { file_name: path }, cx);
                }
                replace(
                    view,
                    if self.stage == 6 { LOCAL } else { LATER },
                    window,
                    cx,
                );
            }
            7 | 9 => {
                if s.code.conflict != Some(Conflict::Removed) {
                    return;
                }
                assert_eq!(path, self.module);
                assert!(s.code.dirty && !doc.files.iter().any(|file| file.path == path));
                if self.stage == 7 {
                    assert_eq!(text(s, cx), LOCAL);
                    view.update(cx, |s, cx| s.keep_code(cx));
                } else {
                    assert_eq!(text(s, cx), LATER);
                    view.update(cx, |s, cx| {
                        s.use_document_code(window, cx);
                        s.save_with_code(cx);
                    });
                    eprintln!("Editor conflict choices and removal recovery verified");
                }
            }
            _ => unreachable!(),
        }
        self.stage += 1;
    }
}

fn submit(view: &Entity<Preview>, request: DocumentOperation, cx: &mut App) {
    view.update(cx, |s, cx| {
        s.document_request(request);
        assert!(s.document.pending.is_some());
        cx.notify();
    });
}

fn press(position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let down = PlatformInput::MouseDown(MouseDownEvent {
        position,
        click_count: 1,
        ..Default::default()
    });
    let up = PlatformInput::MouseUp(MouseUpEvent {
        position,
        click_count: 1,
        ..Default::default()
    });
    window.dispatch_event(down, cx);
    window.dispatch_event(up, cx);
}
