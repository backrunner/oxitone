//! Opt-in smoke: real keyboard dispatch plus scroll/drag controllers using rendered bounds.
use crate::{
    app::preview::Preview,
    piano::layout::{KEY_WIDTH, SCROLLBAR},
};
use gpui::*;

#[cfg(target_os = "macos")]
pub(super) enum Scenario {
    Navigation,
    Explore(super::explore::Smoke),
    Generator(super::generator::Smoke),
}

#[cfg(target_os = "macos")]
impl Scenario {
    pub fn new(navigation: bool) -> Option<Self> {
        super::generator::Smoke::new()
            .map(Self::Generator)
            .or_else(|| super::explore::Smoke::new().map(Self::Explore))
            .or_else(|| navigation.then_some(Self::Navigation))
    }
    pub fn complete(&self) -> bool {
        match self {
            Self::Navigation => true,
            Self::Explore(s) => s.complete,
            Self::Generator(s) => s.complete,
        }
    }
    pub fn step(&mut self, tick: usize, view: &Entity<Preview>, w: &mut Window, cx: &mut App) {
        match self {
            Self::Navigation => step(tick, view, w, cx),
            Self::Explore(s) => s.step(tick, view, w, cx),
            Self::Generator(s) => s.step(view, w, cx),
        }
    }
}

pub fn step(frame: usize, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
    match frame {
        3 => view.read(cx).piano_focus.clone().focus(window, cx),
        4 => {
            // Short patterns use a capped default beat width and may still fit after one step.
            for _ in 0..12 {
                if view.read(cx).piano_layout().unwrap().max_x > 0. {
                    break;
                }
                window.dispatch_keystroke(Keystroke::parse("+").unwrap(), cx);
            }
            assert!(
                view.read(cx).piano_layout().unwrap().max_x > 0.,
                "zoom must create scrollable content"
            );
        }
        5 => {
            assert!(view.read(cx).piano.zoom > 1., "piano keyboard focus/zoom");
            view.update(cx, |state, cx| {
                state.scroll_piano(&ScrollEvent {
                    delta: ScrollDelta::Pixels(point(px(-40.), px(0.))),
                    ..Default::default()
                });
                cx.notify();
            });
        }
        6 => {
            view.update(cx, |state, cx| {
                let l = state.piano_layout().unwrap();
                assert!(l.scroll_x > 0., "piano horizontal scrolling");
                let (start, length) = crate::workspace::state::thumb(
                    l.grid_width,
                    l.grid_width,
                    l.max_x,
                    -l.scroll_x,
                );
                let at = state.piano.origin.get()
                    + point(
                        px(KEY_WIDTH + start + length * 0.5),
                        px(l.height - SCROLLBAR * 0.5),
                    );
                state.press_piano(&MouseDownEvent {
                    position: at,
                    ..Default::default()
                });
                assert!(
                    state.workspace.gesture.is_some(),
                    "piano scrollbar coordinates"
                );
                state.move_gesture(
                    &MouseMoveEvent {
                        position: at + point(px(-30.), px(0.)),
                        pressed_button: Some(MouseButton::Left),
                        ..Default::default()
                    },
                    window,
                );
                state.workspace.gesture = None;
                assert!(
                    state.piano_layout().unwrap().scroll_x < l.scroll_x,
                    "piano scrollbar dragging"
                );
                cx.notify();
            });
        }
        7 => {
            // Arrange now defaults to the full-width piano dock. Open Mixer before focusing it.
            window.dispatch_keystroke(Keystroke::parse("f9").unwrap(), cx);
            assert_eq!(
                view.read(cx).workspace.mode,
                crate::workspace::layout::EditorMode::Mixer
            );
            view.read(cx).mixer_focus.clone().focus(window, cx);
        }
        8 => {
            window.dispatch_keystroke(Keystroke::parse("end").unwrap(), cx);
        }
        9 => {
            let state = view.read(cx);
            let strips = crate::mixer::model::strips(state.project.as_ref().unwrap());
            let last = strips.iter().rev().find(|s| s.id != "mix_master").unwrap();
            assert_eq!(state.selected_scope, last.id, "mixer keyboard selection");
            if state.workspace.mixer.max_offset().x > px(0.) {
                assert!(
                    state.workspace.mixer.offset().x < px(0.),
                    "selected strip is revealed"
                );
            }
            window.dispatch_keystroke(Keystroke::parse("down").unwrap(), cx);
        }
        10 => {
            let state = view.read(cx);
            if state.workspace.mixer.max_offset().y > px(0.) {
                assert!(
                    state.workspace.mixer.offset().y < px(0.),
                    "mixer vertical scrolling"
                );
            }
            assert!(
                !state.playback.playing,
                "navigation must not start playback"
            );
            eprintln!("Preview navigation smoke passed");
        }
        _ => {}
    }
}
