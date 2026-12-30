//! Create a second pattern, edit it before placement and draw it into bar two.
use super::palette::{press, type_letter};
use super::starter_input::{click, drag_first_note, replace, text};
use crate::app::preview::Preview;
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    stage: u8,
    created: String,
    click_revision: Option<u64>,
}

impl Smoke {
    pub fn complete(&self) -> bool {
        self.stage == 7
    }

    pub fn step(&mut self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        let s = view.read(cx);
        let doc = s.document.view.as_ref().unwrap();
        if !s.document_ready() || s.code_commands_pending() || s.code.seen != Some(doc.revision) {
            return;
        }
        // Native mouse events are dispatched after the current GPUI update.
        if let Some(previous) = self.click_revision {
            if doc.revision == previous {
                return;
            }
            assert_eq!(doc.revision, previous + 1, "one edit per click");
            self.click_revision = None;
        }
        if self.stage == 1 && s.piano.selection.is_some() {
            return;
        }
        let order = doc.arrangement_order.as_ref().unwrap();
        let site = s.pattern_site().expect("active pattern has a source site");
        eprintln!(
            "New Pattern step {} · revision {}",
            self.stage, doc.revision
        );
        match self.stage {
            0 => {
                assert_eq!(order.patterns.len(), 1);
                // Start a creation during the final keystroke's debounce. The new
                // pattern must belong to the updated song, even across UI polls.
                let input = s.code.input.clone().unwrap();
                input.update(cx, |state, cx| state.focus(window, cx));
                let edited = text(view.read(cx), cx) + "// second phrase\n";
                replace(view, &edited, window, cx);
                let s = view.read(cx);
                s.workspace_focus.clone().focus(window, cx);
                press("cmd-k", window, cx);
                for letter in ["a", "d", "d", "p", "a", "t", "t", "e", "r", "n"] {
                    type_letter(letter, window, cx);
                }
                press("enter", window, cx);
                assert!(view.read(cx).document.pending.is_some());
            }
            1 => {
                assert_eq!(order.patterns.len(), 2);
                assert_eq!(order.pattern_clips.len(), 1);
                self.created = order.patterns[1].clone();
                assert_eq!(site.pattern_id, self.created);
                assert!(site.outputs.is_empty() && site.references == 0);
                assert!(s.selected_clip.is_none() && s.edit_placement().is_none());
                assert!(text(s, cx).contains("notes: []"));
                assert!(text(s, cx).contains("// second phrase"));
                let layout = s.piano_layout().unwrap();
                let note = s.piano.origin.get()
                    + point(
                        px(layout.x(0.5)),
                        px(layout.y(65) + layout.key_height * 0.5),
                    );
                self.click_revision = Some(doc.revision);
                click(note, window, cx);
            }
            2 => {
                assert_eq!(site.outputs[0].note.pitch, 65);
                assert!(text(s, cx).contains("pitch: 65"));
                drag_first_note(view, window, cx);
            }
            3 => {
                assert_eq!(site.outputs[0].note.pitch, 68);
                let code = text(s, cx);
                assert!(!code.contains("patternNotes") && !code.contains("pitch: 65"));
                let input = s.code.input.clone().unwrap();
                input.update(cx, |state, cx| state.focus(window, cx));
                replace(
                    view,
                    &code.replacen("pitch: 68", "pitch: 66", 1),
                    window,
                    cx,
                );
                press("cmd-s", window, cx);
            }
            4 => {
                assert!(!doc.modified);
                assert_eq!(site.outputs[0].note.pitch, 66);
                let row = s.document.playlist.rows.borrow()[&order.tracks[0]];
                let position = point(row.origin.x + px(4. * s.zoom + 2.), row.center().y);
                assert!(s.document.playlist.viewport.get().contains(&position));
                self.click_revision = Some(doc.revision);
                click(position, window, cx);
            }
            5 => {
                assert_eq!(order.pattern_clips.len(), 2);
                assert_eq!(site.pattern_id, self.created);
                assert_eq!(site.references, 1);
                assert_eq!(site.placements.first(), s.selected_clip.as_ref());
                let snapshot = &s.project.as_ref().unwrap().snapshot;
                let clip = snapshot
                    .pattern_clips
                    .iter()
                    .find(|clip| Some(&clip.id) == s.selected_clip.as_ref())
                    .unwrap();
                assert_eq!(clip.track_id, order.tracks[0]);
                assert_eq!(clip.pattern_id, self.created);
                assert_eq!(clip.start_beat.to_f64(), 4., "first beat of bar two");
                assert_eq!(site.outputs[0].note.start, 0.5);
                assert!(text(s, cx).contains("pitch: 66"));
                press("cmd-s", window, cx);
            }
            6 => {
                assert!(!doc.modified);
                assert_eq!(doc.saved_revision, doc.revision as i64);
                eprintln!("New Pattern verified before and after placement");
            }
            _ => unreachable!(),
        }
        self.stage += 1;
    }
}
