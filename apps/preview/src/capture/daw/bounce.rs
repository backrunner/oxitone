//! Bounce a Track from its header button, then save so the caller can reopen the result.

use crate::app::preview::Preview;
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    stage: u8,
    tracks: usize,
    done: bool,
}

impl Smoke {
    pub(super) fn complete(&self) -> bool {
        self.done || std::env::var_os("OXITONE_PREVIEW_CAPTURE_BOUNCE").is_none()
    }

    pub(super) fn step(&mut self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        if self.complete() {
            return;
        }
        let state = view.read(cx);
        let snapshot = &state.project.as_ref().unwrap().snapshot;
        let document = state.document.view.as_ref().unwrap();
        if let Some(error) = &state.document.error {
            panic!("{}", error.message);
        }
        match self.stage {
            0 => {
                if !state.document_ready() {
                    return;
                }
                self.tracks = snapshot.tracks.len();
                let first = &document.arrangement_order.as_ref().unwrap().tracks[0];
                let position = self.button(state, first);
                let press = PlatformInput::MouseDown(MouseDownEvent {
                    position,
                    button: MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                });
                let release = PlatformInput::MouseUp(MouseUpEvent {
                    position,
                    button: MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                });
                window.dispatch_event(press, cx);
                window.dispatch_event(release, cx);
                assert_eq!(view.read(cx).document_state().0, "Bouncing track");
            }
            1 => {
                if !state.document_ready() || snapshot.tracks.len() == self.tracks {
                    return;
                }
                let order = &document.arrangement_order.as_ref().unwrap().tracks;
                assert_eq!(order.len(), self.tracks + 1);
                let track = |id: &String| snapshot.tracks.iter().find(|t| t.id == *id).unwrap();
                let (original, audio) = (track(&order[0]), track(order.last().unwrap()));
                assert_eq!(original.enabled, Some(false));
                let name = format!("{} (bounced)", original.name.as_deref().unwrap());
                assert_eq!(audio.name.as_ref(), Some(&name));
                assert_eq!(audio.sample_clip_ids.len(), 1);
                view.update(cx, |v, cx| v.save_with_code(cx));
            }
            _ => {
                if !state.document_ready()
                    || document.modified
                    || document.saved_revision != document.revision as i64
                {
                    return;
                }
                // Leave the pointer on the other Track, so the capture shows its buttons.
                let second = &document.arrangement_order.as_ref().unwrap().tracks[1];
                let position = self.button(state, second);
                let hover = PlatformInput::MouseMove(MouseMoveEvent {
                    position,
                    ..Default::default()
                });
                window.dispatch_event(hover, cx);
                eprintln!("Bounce smoke passed");
                self.done = true;
            }
        }
        self.stage = self.stage.saturating_add(1);
    }

    fn button(&self, state: &Preview, track: &str) -> Point<Pixels> {
        let key = format!("track-bounce-{track}");
        let controls = state.document.playlist.controls.borrow();
        controls.get(&key).expect("bounce button").center()
    }
}
