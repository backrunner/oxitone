//! A failed code edit must not export the previous playable graph.
use super::starter_input::{replace, text};
use crate::{app::preview::Preview, export::Source};
use gpui::*;

#[derive(Default)]
pub(super) struct Revision {
    stage: u8,
    ticks: u16,
    original: String,
}

impl Revision {
    pub fn ready(&mut self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) -> bool {
        let s = view.read(cx);
        if self.stage >= 5 {
            return true;
        }
        self.ticks += 1;
        assert!(self.ticks <= 180,
            "Export source stalled at stage {}: {:?}, input focused {}, pending {}, modal {}, rate {}, graph {:?}, document {:?}",
            self.stage, s.export_source_status(), s.code_focused(window, cx), s.document.pending.is_some(),
            s.document.export.open, s.document.export.sample_rate, s.project.as_ref().map(|p| p.snapshot.revision),
            s.document.view.as_ref().map(|doc| (doc.revision, doc.accepted_revision, &doc.status)),
        );
        match self.stage {
            0 => {
                if !s.document_ready() {
                    return false;
                }
                view.update(cx, |v, cx| {
                    v.document.show_code = true;
                    v.code.focus_pending = true;
                    cx.notify();
                });
            }
            1 => {
                if !s.code_focused(window, cx) {
                    return false;
                }
                self.original = text(s, cx);
                replace(
                    view,
                    &format!("{}\nconst invalid = ;\n", self.original),
                    window,
                    cx,
                );
                open_immediately(view, window, cx);
            }
            2 => {
                if s.export_source_status() == Source::Checking {
                    return false;
                }
                assert!(s.document.export.open);
                assert!(matches!(s.export_source_status(), Source::Blocked(_)));
                assert_eq!(s.document.view.as_ref().unwrap().status, "invalid");
                assert!(
                    s.project.is_some(),
                    "the last playable snapshot is retained"
                );
                view.update(cx, |v, cx| {
                    v.start_export(cx);
                    assert!(!v.document.export.running);
                });
                window.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            }
            3 => {
                assert!(!s.document.export.open);
                let fixed = self
                    .original
                    .replace("'Untitled'", "'Revised', sampleRate: 96000");
                assert_ne!(fixed, self.original);
                replace(view, &fixed, window, cx);
                open_immediately(view, window, cx);
            }
            4 => {
                if s.export_source_status() == Source::Checking {
                    return false;
                }
                assert_eq!(s.export_source_status(), Source::Ready);
                assert!(s.document_ready());
                assert!(s.document.export.open);
                assert_eq!(s.project.as_ref().unwrap().snapshot.sample_rate, 96_000);
                if s.document.export.sample_rate != 96_000 {
                    return false;
                }
                assert!(s.document.export.output_path.ends_with("Revised.wav"));
                eprintln!("Export source smoke passed: held the old graph, refused invalid code and adopted the corrected 96 kHz draft");
            }
            _ => return true,
        }
        self.ticks = 0;
        self.stage += 1;
        false
    }
}

fn open_immediately(view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
    window.dispatch_keystroke(Keystroke::parse("cmd-shift-r").unwrap(), cx);
    view.update(cx, |v, cx| {
        assert!(v.document.export.open);
        assert_eq!(v.export_source_status(), Source::Checking);
        v.start_export(cx);
        assert!(!v.document.export.running);
    });
}
