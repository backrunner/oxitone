//! Exercise a newly created disposable project through the embedded editor and piano.
use super::starter_input::{add_module, drag_first_note, replace, text};
use crate::{app::preview::Preview, transport::playback::frame};
use gpui::*;

const FIXTURE: &str = "OXITONE_PREVIEW_CAPTURE_STARTER";
const PART: &str = "export const bpm = 148;\n";

#[derive(Default)]
pub struct Smoke {
    stage: u8,
    empty: super::empty::Smoke,
    entry: String,
    cursor: usize,
    release_y: f32,
    zoom: super::piano_zoom::Smoke,
    conflicts: super::code_conflicts::Smoke,
    pattern: super::new_pattern::Smoke,
}

impl Smoke {
    pub fn enabled(&self) -> bool {
        std::env::var_os(FIXTURE).is_some()
    }

    pub fn complete(&self) -> bool {
        self.empty.complete() && (self.stage == 10 || !self.enabled())
    }

    /// Exit through the actual confirmation flow before the editor can debounce.
    pub fn finish(&self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        assert_eq!(self.stage, 10);
        let edited = text(view.read(cx), cx) + "// saved on close\n";
        if view
            .read(cx)
            .document
            .view
            .as_ref()
            .unwrap()
            .archive_path
            .is_some()
        {
            let earlier = text(view.read(cx), cx) + "// superseded\n";
            replace(view, &earlier, window, cx);
            view.update(cx, |s, cx| s.flush_code(cx));
            assert!(view.read(cx).code.request.is_some());
        }
        replace(view, &edited, window, cx);
        view.update(cx, |s, cx| {
            assert!(!s.request_close(window, cx));
            assert!(s.code.request.is_some());
        });
        window.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
        assert!(view.read(cx).close.saving());
        eprintln!("Starter save queued before closing");
        // A display link can stop after the user minimizes an in-flight close.
        window.minimize_window();
    }

    pub fn step(&mut self, tick: usize, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        if !self.empty.complete() {
            self.empty.step(tick, view, window, cx);
            return;
        }
        let s = view.read(cx);
        let Some(doc) = &s.document.view else { return };
        if tick > 0 && tick % 20 == 0 {
            eprintln!(
                "Starter stage {} · revision {} {} · pending {:?} · dirty {} · {:?}",
                self.stage,
                doc.revision,
                doc.status,
                s.document.pending,
                s.code.dirty,
                s.active_diagnostic().map(|d| &d.message)
            );
        }
        if self.stage == 4 && !self.zoom.complete() {
            self.zoom.step(view, window, cx);
            return;
        }
        if self.stage == 8 && !self.conflicts.complete() {
            self.conflicts.step(view, window, cx);
            return;
        }
        if self.stage == 9 && !self.pattern.complete() {
            self.pattern.step(view, window, cx);
            return;
        }
        if tick < 3 || (self.stage != 7 && !s.document_ready()) {
            return;
        }
        let key = |name: &'static str, window: &mut Window, cx: &mut App| {
            window.dispatch_keystroke(Keystroke::parse(name).unwrap(), cx);
        };
        match self.stage {
            0 => {
                assert_eq!(
                    std::env::var("OXITONE_PREVIEW_SIMULATED").as_deref(),
                    Ok("1")
                );
                assert_eq!(
                    doc.archive_path.as_ref().unwrap_or(&doc.project_root),
                    &std::env::var(FIXTURE).unwrap()
                );
                assert_eq!(doc.revision, 0);
                self.entry = doc.entry.clone().unwrap();
                assert!(self.entry.ends_with("/src/song.ts"));
                assert_music(s, 60, 120.);
                key("cmd-e", window, cx);
            }
            1 => {
                if !s.code_focused(window, cx) {
                    return;
                }
                assert_eq!(s.code.file.as_ref(), Some(&self.entry));
                let original = text(s, cx);
                let first = original.replacen("pitch: 60", "pitch: 59", 1);
                replace(view, &first, window, cx);
                view.update(cx, |s, cx| {
                    s.flush_code(cx);
                    assert!(s.code.request.is_some());
                });
                // Keep typing during the build, then close the panel before Change is delivered.
                replace(
                    view,
                    &first.replacen("setTempo(120)", "setTempo(125)", 1),
                    window,
                    cx,
                );
                self.cursor = view.read(cx).code.input.as_ref().unwrap().read(cx).cursor();
                key("cmd-e", window, cx);
                assert!(!view.read(cx).code_open());
                key("cmd-s", window, cx);
            }
            2 => {
                if doc.modified || doc.revision < 2 || s.code_commands_pending() {
                    return;
                }
                assert_eq!(doc.saved_revision, doc.revision as i64);
                assert!(!s.code_open());
                assert_music(s, 59, 125.);
                self.release_y = drag_first_note(view, window, cx);
            }
            3 => {
                if s.code.seen != Some(doc.revision) {
                    return;
                }
                assert_music(s, 62, 125.);
                assert!(
                    (s.piano_layout().unwrap().y(62) - self.release_y).abs() < 0.01,
                    "accepted note should stay where the user released it"
                );
                assert!(!s.code_open());
                let hidden = text(s, cx);
                assert!(hidden.contains("pitch: 62") && !hidden.contains(".edit("));
                assert_eq!(
                    s.code.input.as_ref().unwrap().read(cx).cursor(),
                    self.cursor
                );
                view.update(cx, |s, _| {
                    s.dock_browser();
                    s.workspace.browser_width = 360.;
                    s.code.width = 960.;
                });
                key("cmd-e", window, cx);
            }
            4 => {
                if !s.code_focused(window, cx) {
                    return;
                }
                add_module(s, window, cx);
            }
            5 => {
                if !s
                    .code
                    .file
                    .as_deref()
                    .is_some_and(|p| p.ends_with("/src/part-1.ts"))
                {
                    return;
                }
                assert!(s.code_focused(window, cx));
                assert_eq!(text(s, cx), "export {};\n");
                view.update(cx, |s, cx| {
                    s.document.browser_open = false;
                    s.workspace.browser_docked = false;
                    s.workspace.browser_width = 240.;
                    s.code.width = 520.;
                    s.review_module_deletion(cx);
                    assert!(s.reviewing_module_deletion());
                });
                replace(view, PART, window, cx);
                view.update(cx, |s, cx| {
                    s.confirm_module_deletion(cx);
                    assert!(s.document.pending.is_none());
                    s.select_code_file(self.entry.clone(), cx);
                });
            }
            6 => {
                if s.code.file.as_ref() != Some(&self.entry) || !s.code_focused(window, cx) {
                    return;
                }
                assert_eq!(
                    s.code.input.as_ref().unwrap().read(cx).cursor(),
                    self.cursor
                );
                assert!(doc
                    .files
                    .iter()
                    .any(|f| f.path.ends_with("/src/part-1.ts") && f.text == PART));
                let bad = text(s, cx).replacen("setTempo(125)", "setTempo(/* 🎵 */ !)", 1);
                replace(view, &bad, window, cx);
                key("cmd-s", window, cx);
            }
            7 => {
                if doc.status != "invalid"
                    || s.document.pending.is_some()
                    || s.code_commands_pending()
                    || s.code.seen != Some(doc.revision)
                {
                    return;
                }
                assert_eq!(doc.saved_revision, 2, "invalid draft never reaches disk");
                assert!(doc.modified && doc.accepted_revision < doc.revision as i64);
                assert_music(s, 62, 125.);
                let repaired = super::starter_input::locate_error(view, window, cx);
                replace(view, &repaired, window, cx);
                view.update(cx, |s, cx| {
                    assert!(
                        !s.request_close(window, cx),
                        "latest input must prevent close"
                    );
                    assert!(s.close.open);
                    s.close.cancel();
                });
                key("cmd-s", window, cx);
            }
            8 => {
                if doc.modified || s.code_commands_pending() || s.code.seen != Some(doc.revision) {
                    return;
                }
                assert_eq!(doc.saved_revision, doc.revision as i64);
                assert_music(s, 62, 148.);
                assert!(s.code_open() && s.code.conflict.is_none());
                assert!(text(s, cx).contains("setTempo(bpm)"));
                assert!(s.active_diagnostic().is_none());
                eprintln!("Starter round trip verified at 148 BPM");
            }
            9 => {
                assert!(!doc.modified);
                assert_music(s, 66, 148.);
            }
            _ => unreachable!(),
        }
        self.stage += 1;
    }
}

fn assert_music(s: &Preview, pitch: u8, bpm: f64) {
    let project = s.project.as_ref().unwrap();
    let expected = f64::from(project.snapshot.sample_rate) * 60. / bpm;
    assert!((frame(project, 1.) as f64 - expected).abs() <= 1.);
    assert_eq!(s.pattern_site().unwrap().outputs[0].note.pitch, pitch);
}
