//! Check the narrow piano after docking both sidebars, using actual native clicks.
use super::starter_input::click;
use crate::{app::preview::Preview, piano::tool_menu::ToolMenu};
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    stage: u8,
    before: f32,
    document: (u64, i64, bool),
}

impl Smoke {
    pub fn complete(&self) -> bool {
        self.stage == 4
    }

    pub fn step(&mut self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        let s = view.read(cx);
        let trigger = s.piano.zoom_button.get();
        let document = s.document.view.as_ref().unwrap();
        let revision = (
            document.revision,
            document.saved_revision,
            document.modified,
        );
        match self.stage {
            0 => {
                let width = s.piano.viewport.get().width;
                if !s.code_focused(window, cx) || width >= px(336.) || trigger.size.width == px(0.)
                {
                    return;
                }
                let left = s.piano.origin.get().x;
                assert!(trigger.left() >= left && trigger.right() <= left + width);
                self.before = s.piano.zoom;
                self.document = revision;
                click(trigger.center(), window, cx);
            }
            1 => {
                if !matches!(s.piano.tool_menu, Some(ToolMenu::Zoom)) {
                    return;
                }
            }
            2 => {
                // The center button in the five-control popover zooms in.
                click(trigger.bottom_left() + point(px(82.), px(24.)), window, cx);
            }
            3 => {
                if s.piano.zoom == self.before {
                    return;
                }
                assert!(s.piano.zoom > self.before);
                assert_eq!(revision, self.document, "zoom must not change the draft");
                window.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
                let s = view.read(cx);
                assert!(s.piano.tool_menu.is_none());
                s.code
                    .input
                    .clone()
                    .unwrap()
                    .update(cx, |input, cx| input.focus(window, cx));
                eprintln!("Narrow piano zoom and Escape verified");
            }
            _ => unreachable!(),
        }
        self.stage += 1;
    }
}
