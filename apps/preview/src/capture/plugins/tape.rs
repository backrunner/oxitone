//! Verify native hit targets and fine adjustment on both tape reels.
use super::builtin::pointer;
use crate::{
    app::preview::Preview, document::wire::DocumentOperation, plugin::panel::window::PluginWindow,
};
use gpui::*;

#[derive(Default)]
pub struct Smoke {
    stage: u8,
    pages: usize,
    at: Point<Pixels>,
    revision: u64,
}

impl Smoke {
    pub fn step(
        &mut self,
        view: &Entity<Preview>,
        panel: &Entity<PluginWindow>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let revision = |cx: &App| view.read(cx).document.view.as_ref().unwrap().revision;
        let values = |cx: &App| {
            ["wow", "flutter"].map(|id| {
                panel
                    .read(cx)
                    .details
                    .as_ref()
                    .unwrap()
                    .parameters
                    .iter()
                    .find(|p| !p.host && p.spec.id == id)
                    .unwrap()
                    .value
            })
        };
        let check = |cx: &App, expected: [f64; 2]| {
            assert!(
                values(cx)
                    .into_iter()
                    .zip(expected)
                    .all(|(a, b)| (a - b).abs() < 1e-6),
                "expected {expected:?}, actual {:?}",
                values(cx)
            );
        };
        if panel.read(cx).width < 720. && self.pages < 5 {
            if self.pages == 0 {
                self.revision = revision(cx);
            }
            assert_eq!(revision(cx), self.revision);
            let selected = [0, 1, 2, 1, 0][self.pages];
            let plugin = panel.read(cx);
            assert_eq!(plugin.compact_plot, selected);
            assert_eq!(
                plugin.parameter_bounds.borrow().contains_key("surface:wow"),
                selected == 0
            );
            self.pages += 1;
            if self.pages <= 4 {
                let key = if self.pages <= 2 {
                    "plot-next"
                } else {
                    "plot-prev"
                };
                let at = plugin.parameter_bounds.borrow()[key].center();
                pointer(window, at, 0, cx);
                pointer(window, at, 2, cx);
                return false;
            }
            eprintln!("Compact tape navigation verified all three views without changing source");
        }
        match self.stage {
            0 | 3 => {
                let id = if self.stage == 0 {
                    "surface:wow"
                } else {
                    "surface:flutter"
                };
                self.at = panel.read(cx).parameter_bounds.borrow()[id].center();
                self.revision = revision(cx);
                pointer(window, self.at, 0, cx);
            }
            1 | 4 => {
                assert!(view.read(cx).document.plugin.gesture.is_some());
                self.at.x += px(36.);
                crate::capture::pointer::dispatch(
                    window,
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position: self.at,
                        modifiers: Modifiers {
                            shift: self.stage == 4,
                            ..Default::default()
                        },
                        pressed_button: Some(MouseButton::Left),
                    }),
                    cx,
                );
            }
            2 | 5 => {
                check(
                    cx,
                    if self.stage == 2 {
                        [0.35, 0.1]
                    } else {
                        [0.35, 0.12]
                    },
                );
                assert_eq!(revision(cx), self.revision);
                pointer(window, self.at, 2, cx);
            }
            6 => {
                check(cx, [0.35, 0.12]);
                assert_eq!(revision(cx), self.revision + 1);
                view.update(cx, |owner, cx| {
                    owner.document_request(DocumentOperation::Save);
                    cx.notify();
                });
            }
            7 => {
                assert!(!view.read(cx).document.view.as_ref().unwrap().modified);
                eprintln!("Graph editing passed: tape reel drags, Shift fine and Save");
                return true;
            }
            _ => unreachable!(),
        }
        self.stage += 1;
        false
    }
}
