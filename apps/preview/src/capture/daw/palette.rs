//! Command palette checks: keys stay inside it, and a chosen entry runs its command.
use crate::app::preview::Preview;
use gpui::*;

pub(super) fn check(view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
    let revision = view.read(cx).document.view.as_ref().unwrap().revision;
    press("cmd-k", window, cx);
    assert!(view.read(cx).palette.open, "Command K opens the palette");
    // Keys that edit or play the song must not reach it while the palette is open.
    for key in ["delete", "cmd-z", "space", "backspace"] {
        press(key, window, cx);
    }
    let state = view.read(cx);
    assert!(state.palette.open && state.document.pending.is_none() && !state.is_playing());
    press("down", window, cx);
    assert_eq!(view.read(cx).palette.selected, 1);
    press("escape", window, cx);
    assert!(!view.read(cx).palette.open, "Escape closes the palette");

    press("cmd-k", window, cx);
    for _ in 0..8 {
        type_letter("x", window, cx);
    }
    press("enter", window, cx);
    assert!(view.read(cx).palette.open, "An empty result has no action");
    press("cmd-backspace", window, cx);
    for key in ["s", "h", "o", "r", "t", "c", "u", "t"] {
        type_letter(key, window, cx);
    }
    assert_eq!(view.read(cx).palette.query, "shortcut");
    press("enter", window, cx);
    let state = view.read(cx);
    assert!(!state.palette.open && state.show_shortcuts);
    press("escape", window, cx);
    let state = view.read(cx);
    assert!(!state.show_shortcuts);
    assert_eq!(state.document.view.as_ref().unwrap().revision, revision);
    eprintln!("Command palette smoke passed: open, key isolation, search, run, Escape");
}

pub(super) fn press(key: &str, window: &mut Window, cx: &mut App) {
    let key = Keystroke::parse_with_os(key, gpui::OperatingSystem::Mac).unwrap();
    window.dispatch_keystroke(key, cx);
}

pub(super) fn type_letter(letter: &'static str, window: &mut Window, cx: &mut App) {
    let mut key = Keystroke::parse(letter).unwrap();
    key.key_char = Some(letter.into());
    window.dispatch_keystroke(key, cx);
}
