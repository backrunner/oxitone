//! Both source surfaces must use the same queue, even on an immediate file switch.
use super::starter_input::{click, replace, text};
use crate::app::preview::Preview;
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    stage: u8,
}

const PART: &str = "synth/parts/beat.ts";
const OTHER: &str = "drums/beat.ts";

impl Smoke {
    pub fn complete(&self) -> bool {
        self.stage == 28
    }

    pub fn step(&mut self, view: &Entity<Preview>, w: &mut Window, cx: &mut App) {
        let s = view.read(cx);
        let tree = &s.code.tree;
        let locate = |path: &str| {
            let bounds = tree.bounds.borrow();
            let area = *bounds
                .get(path)
                .unwrap_or_else(|| panic!("missing {path} at stage {} in {bounds:?}", self.stage));
            assert!(area.size.width > px(90.) && area.size.height > px(18.));
            area.center()
        };
        let opened = |path: &str| {
            s.code.file.as_ref().is_some_and(|p| p.ends_with(path)) && s.code_focused(w, cx)
        };
        match self.stage {
            0 => {
                w.dispatch_keystroke(Keystroke::parse("cmd-e").unwrap(), cx);
            }
            1 => {
                if !tree.visible || tree.bounds.borrow().is_empty() {
                    return;
                }
                assert!(tree.bounds.borrow().contains_key(PART));
                click(locate("synth/parts"), w, cx);
            }
            2 => {
                assert!(!tree.bounds.borrow().contains_key(PART));
                w.dispatch_keystroke(Keystroke::parse("right").unwrap(), cx);
            }
            3 => click(locate(PART), w, cx),
            4 => {
                if !opened(PART) {
                    return;
                }
                assert_eq!(text(s, cx), "export const beats = 8;\n");
                let other = locate(OTHER);
                replace(view, "export const beats = 16;\n", w, cx);
                click(other, w, cx);
            }
            5 => {
                if !opened(OTHER) || !s.document_ready() {
                    return;
                }
                assert_eq!(text(s, cx), "export const beats = 4;\n");
                assert!(s
                    .document
                    .view
                    .as_ref()
                    .unwrap()
                    .files
                    .iter()
                    .any(|f| f.path.ends_with(PART) && f.text.contains("16")));
                view.update(cx, |s, cx| {
                    s.code.width = 344.;
                    cx.notify();
                });
            }
            6 => {
                assert!(!tree.visible);
                click(tree.button.get().center(), w, cx);
            }
            7 => {
                assert!(tree.drawer && tree.visible);
                click(locate(PART), w, cx);
            }
            8 => {
                if !opened(PART) {
                    return;
                }
                assert!(!tree.drawer);
                assert_eq!(text(s, cx), "export const beats = 16;\n");
                click(s.code.add_bounds.get().center(), w, cx);
            }
            9 => {
                if !opened("synth/parts/part-1.ts") || !s.document_ready() {
                    return;
                }
                assert_eq!(text(s, cx), "export {};\n");
                w.dispatch_keystroke(Keystroke::parse("cmd-shift-e").unwrap(), cx);
            }
            10 => {
                assert!(tree.drawer && tree.visible);
                assert!(tree.bounds.borrow().contains_key("synth/parts/part-1.ts"));
                w.dispatch_keystroke(Keystroke::parse("end").unwrap(), cx);
                w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
            }
            11 => {
                if !opened("/song.ts") {
                    return;
                }
                assert!(!tree.drawer && !s.is_playing());
                assert!(text(s, cx).contains("133"));
                w.dispatch_keystroke(Keystroke::parse("cmd-s").unwrap(), cx);
                view.update(cx, |s, cx| {
                    s.code.width = 632.;
                    cx.notify();
                });
            }
            12 => {
                let doc = s.document.view.as_ref().unwrap();
                if doc.saving || doc.saved_revision != doc.revision as i64 {
                    return;
                }
                assert!(!doc.modified);
                assert!(tree.visible && !tree.drawer);
                click(tree.button.get().center(), w, cx);
            }
            13 => assert!(!tree.visible),
            14 | 17 | 20 | 24 => {
                if matches!(self.stage, 17 | 20) {
                    if !opened(PART) {
                        return;
                    }
                    assert_eq!(text(s, cx), "export const beats = 16;\n");
                    assert!(!tree.visible);
                }
                w.dispatch_keystroke(Keystroke::parse("cmd-p").unwrap(), cx);
            }
            15 | 18 | 21 | 25 => {
                assert!(s.file_search_focused(w, cx));
                let query = match self.stage {
                    15 => "synth beat",
                    18 => "missing file",
                    21 => "beat",
                    _ => "song",
                };
                for c in query.chars() {
                    w.dispatch_keystroke(
                        Keystroke {
                            modifiers: Modifiers::none(),
                            key: if c == ' ' {
                                "space".into()
                            } else {
                                c.to_string()
                            },
                            key_char: Some(c.to_string()),
                        },
                        cx,
                    );
                }
            }
            16 => {
                assert!(tree.bounds.borrow().contains_key(PART));
                assert!(!tree.bounds.borrow().contains_key(OTHER));
                assert!(!s.is_playing());
                w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
            }
            19 => {
                assert!(tree.bounds.borrow().is_empty());
                assert!(s.code.file.as_ref().is_some_and(|p| p.ends_with(PART)));
                assert!(!s.is_playing());
                w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            }
            22 => {
                assert!(tree.bounds.borrow().contains_key(PART));
                assert!(tree.bounds.borrow().contains_key(OTHER));
                w.dispatch_keystroke(Keystroke::parse("down").unwrap(), cx);
                w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
            }
            23 => {
                if !s.code_focused(w, cx) {
                    return;
                }
                assert!(opened(PART));
                assert!(!tree.visible);
                click(tree.button.get().center(), w, cx);
            }
            26 => {
                assert!(tree.bounds.borrow().contains_key("song.ts"));
                w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
            }
            27 => {
                if !opened("/song.ts") {
                    return;
                }
                assert!(text(s, cx).contains("133"));
                assert!(!s.is_playing());
                assert!(tree.search_input().is_none());
                eprintln!("Project tree smoke passed: folders, keyboard, narrow drawer, unsent buffer, duplicate names, sibling module, save and quick open");
            }
            _ => return,
        }
        self.stage += 1;
    }
}
