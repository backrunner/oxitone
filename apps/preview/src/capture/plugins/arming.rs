//! Arm by ID through the real host without starting a take or opening a vendor UI.
use crate::{
    plugin::panel::window::{ParameterFilter, PluginWindow},
    vst3::recording::Mode,
};
use gpui::*;

pub(super) fn step(
    step: usize,
    panel: &Entity<PluginWindow>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let state = panel.read(cx);
    let selection = &state.recording_selection;
    assert!(state.recording.is_none());
    let click = |key: &str| {
        let p = state
            .parameter_bounds
            .borrow()
            .get(key)
            .unwrap_or_else(|| panic!("recording action missing {key}"))
            .center();
        super::builtin::pointer(window, p, 0, cx);
        super::builtin::pointer(window, p, 2, cx);
    };
    let press = |key: &'static str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    };
    eprintln!("Arm parameter · step {step}");
    match step {
        0 => click("record:toggle"),
        1 => {
            assert!(state.arming_rows());
            click("record:Write");
        }
        2 => {
            assert_eq!(selection.mode, Mode::Write);
            click("record:0");
        }
        3 => {
            assert!(selection.parameters.contains(&0));
            press("cmd-f", window, cx);
        }
        4 => super::inspector::type_query(window, cx, "4095"),
        5 => {
            assert_eq!(state.visible_parameters().len(), 1);
            click("record:4095");
        }
        6 => {
            assert_eq!(
                selection.parameters.iter().copied().collect::<Vec<_>>(),
                [0, 4095]
            );
            press("escape", window, cx);
        }
        7 => click("filter:Armed"),
        8 => {
            assert!(state.filter == ParameterFilter::Armed);
            assert_eq!(state.visible_parameters().len(), 2);
            if std::env::var("OXITONE_PREVIEW_CAPTURE_INSPECT").as_deref() == Ok("armed") {
                return true;
            }
            click("record:0");
        }
        9 => {
            assert_eq!(state.visible_parameters().len(), 1);
            click("record:4095");
        }
        10 => {
            assert!(selection.parameters.is_empty() && state.visible_parameters().is_empty());
            click("record:toggle");
        }
        _ => {
            assert!(!state.arming_rows() && state.filter == ParameterFilter::All);
            assert_eq!(state.visible_parameters().len(), 4096);
            eprintln!("Arming verified by numeric ID");
            return true;
        }
    }
    false
}
