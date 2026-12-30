//! Disposable CLI empty-template fixture. The capture goes through actual GPUI hit tests.
use super::{
    palette::press,
    starter_input::{click, replace, text},
};
use crate::app::preview::Preview;
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    stage: u8,
    code_checked: bool,
    revision: u64,
}

impl Smoke {
    pub fn complete(&self) -> bool {
        self.stage == 7 || std::env::var_os("OXITONE_PREVIEW_CAPTURE_EMPTY").is_none()
    }

    pub fn step(&mut self, tick: usize, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        let s = view.read(cx);
        let Some(doc) = &s.document.view else {
            return;
        };
        if tick > 0 && tick % 20 == 0 {
            eprintln!(
                "Empty project stage {} at {} {} · {:?}",
                self.stage,
                doc.revision,
                doc.status,
                s.active_diagnostic().map(|d| &d.message)
            );
        }
        if tick < 3 || !s.document_ready() {
            return;
        }
        if self.stage <= 3 {
            assert_eq!(s.cue_frame, 0, "the empty-state buttons must not seek");
            assert_eq!(
                s.position_frame(),
                0,
                "the playhead must remain at the start"
            );
        }
        if !self.code_checked {
            if s.code_open() {
                if s.code_focused(window, cx) {
                    press("cmd-e", window, cx);
                    self.code_checked = true;
                }
            } else {
                let button = s.document.playlist.controls.borrow()["empty-code"];
                click(button.center(), window, cx);
            }
            return;
        }
        let song = &s.project.as_ref().unwrap().snapshot;
        let order = doc.arrangement_order.as_ref().unwrap();
        if matches!(self.stage, 1..=4) {
            if doc.revision == self.revision {
                return;
            }
            assert_eq!(doc.revision, self.revision + 1, "one transaction per edit");
        }
        self.revision = doc.revision;
        match self.stage {
            0 | 2 => {
                assert!(
                    song.tracks.is_empty() && song.channels.is_empty() && song.patterns.is_empty()
                );
                assert!(song.pattern_clips.is_empty());
                if self.stage == 0 {
                    let button = s.document.playlist.controls.borrow()["first-instrument"];
                    assert!(s
                        .document
                        .playlist
                        .viewport
                        .get()
                        .contains(&button.center()));
                    click(button.center(), window, cx);
                } else {
                    press("cmd-shift-z", window, cx);
                }
            }
            1 | 3 => {
                assert_eq!(song.channels.len(), 1);
                assert_eq!(song.tracks.len(), 1);
                assert_eq!(order.patterns.len(), 1);
                assert_eq!(order.pattern_clips.len(), 1);
                assert_eq!(s.selected_clip.as_ref(), order.pattern_clips.first());
                assert!(s.pattern_site().unwrap().outputs.is_empty());
                if self.stage == 1 {
                    press("cmd-z", window, cx);
                } else {
                    let layout = s.piano_layout().unwrap();
                    let note = s.piano.origin.get()
                        + point(
                            px(layout.x(0.5)),
                            px(layout.y(65) + layout.key_height * 0.5),
                        );
                    click(note, window, cx);
                }
            }
            4 => {
                assert_eq!(s.pattern_site().unwrap().outputs[0].note.pitch, 65);
                press("cmd-e", window, cx);
            }
            5 => {
                if !s.code_focused(window, cx) || s.code.seen != Some(doc.revision) {
                    return;
                }
                let code = text(s, cx);
                assert!(code.contains("placeOnNewTrack") && code.contains("pitch: 65"));
                assert!(!code.contains("patternNotes"));
                replace(view, &code.replace("pitch: 65", "pitch: 63"), window, cx);
                press("cmd-s", window, cx);
            }
            6 => {
                if doc.modified
                    || doc.saving
                    || doc.saved_revision != doc.revision as i64
                    || s.code_commands_pending()
                {
                    return;
                }
                assert_eq!(s.pattern_site().unwrap().outputs[0].note.pitch, 63);
                assert!(text(s, cx).contains("pitch: 63"));
                eprintln!("Empty project smoke passed: instrument track, undo, redo, piano note, source edit, save");
            }
            _ => return,
        }
        self.stage += 1;
    }
}
