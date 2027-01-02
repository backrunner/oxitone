//! Mix down a Track from its header button, through the real dialog and background
//! render. The output stays in a temporary folder.

use crate::app::preview::Preview;
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    output: Option<tempfile::TempDir>,
    stage: u8,
    done: bool,
}

pub(super) fn requested() -> bool {
    std::env::var("OXITONE_PREVIEW_CAPTURE_EXPORT").is_ok_and(|value| value == "track")
}

impl Smoke {
    pub(super) fn complete(&self) -> bool {
        self.done || !requested()
    }

    pub(super) fn step(&mut self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        if self.complete() {
            return;
        }
        let state = view.read(cx);
        let track = state.project.as_ref().unwrap().snapshot.tracks[0].clone();
        let export = &state.document.export;
        match self.stage {
            0 => {
                let key = format!("track-mixdown-{}", track.id);
                let button = state.document.playlist.controls.borrow().get(&key).copied();
                let position = button.expect("mixdown button is laid out").center();
                for event in [
                    PlatformInput::MouseDown(MouseDownEvent {
                        position,
                        button: MouseButton::Left,
                        click_count: 1,
                        ..Default::default()
                    }),
                    PlatformInput::MouseUp(MouseUpEvent {
                        position,
                        button: MouseButton::Left,
                        click_count: 1,
                        ..Default::default()
                    }),
                ] {
                    window.dispatch_event(event, cx);
                }
            }
            1 => {
                assert!(export.open, "the header button must open the dialog");
                let name = track.name.as_deref().unwrap();
                assert!(export.output_path.ends_with(&format!("-{name}.wav")));
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("track.wav").display().to_string();
                self.output = Some(dir);
                view.update(cx, |v, cx| {
                    v.document.export.output_path = path;
                    v.start_export(cx);
                    assert!(v.document.export.running);
                });
            }
            _ => {
                if export.running {
                    return;
                }
                assert!(export.error.is_none(), "{:?}", export.error);
                let files = &export.report.as_ref().expect("missing report").files;
                assert_eq!(files.len(), 1);
                assert_eq!(files[0].stem.as_ref(), Some(&track.id));
                assert!(files[0].peak_dbfs > -60. && files[0].duration_seconds > 0.);
                let rate = files[0].sample_rate;
                eprintln!("Audio export smoke passed for track at {rate} Hz");
                self.done = true;
            }
        }
        self.stage = self.stage.saturating_add(1);
    }
}
