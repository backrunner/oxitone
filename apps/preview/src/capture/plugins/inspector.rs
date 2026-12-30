//! Disposable native parameter browser and Inspect interaction scenarios.
use super::builtin::pointer;
use crate::{
    app::preview::Preview,
    capture::panel_frames,
    plugin::panel::window::{DetailTab, ParameterFilter, PluginWindow},
};
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    pub active: bool,
    step: usize,
    arm_step: usize,
    arming_complete: bool,
    revision: u64,
    position: Point<Pixels>,
    paint_wait: u8,
}

pub(super) fn type_query(w: &mut Window, cx: &mut App, value: &str) {
    for c in value.chars() {
        w.dispatch_keystroke(
            Keystroke {
                key: if c == ' ' {
                    "space".into()
                } else {
                    c.to_string()
                },
                modifiers: Modifiers::none(),
                key_char: Some(c.to_string()),
            },
            cx,
        );
    }
}

impl Smoke {
    pub fn begin(&mut self) {
        if std::env::var_os("OXITONE_PREVIEW_CAPTURE_INSPECT").is_some() {
            self.active = true;
            panel_frames::begin();
        }
    }

    pub fn step(
        &mut self,
        view: &Entity<Preview>,
        panel: &Entity<PluginWindow>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let state = panel.read(cx);
        let info = state.details.as_ref().unwrap();
        let dense = info.info.descriptor.plugin_id.starts_with("vst3.");
        let doc = view.read(cx).document.view.as_ref().unwrap();
        assert!(!view.read(cx).playback.playing && !doc.modified);
        let center = |key: &str| {
            state
                .parameter_bounds
                .borrow()
                .get(key)
                .unwrap_or_else(|| panic!("missing {key}"))
                .center()
        };
        let click = |key: &str| {
            let p = center(key);
            pointer(window, p, 0, cx);
            pointer(window, p, 2, cx);
        };
        let control_count = || {
            state
                .parameter_bounds
                .borrow()
                .keys()
                .filter(|k| k.starts_with("plugin:"))
                .count()
        };
        let hit = |id: &str| {
            let p = center(&format!("plugin:{id}"));
            assert!(
                state.scroll.bounds().contains(&p),
                "parameter {id} at {p:?} outside {:?}",
                state.scroll.bounds()
            );
            p
        };
        let press = |key: &'static str, w: &mut Window, cx: &mut App| {
            let consumed = w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            if matches!(key, "home" | "end") {
                assert!(consumed, "panel did not handle {key}");
            }
        };
        let total = info.info.descriptor.parameters.len();
        if self.step == 0 {
            let timings = panel_frames::finish();
            eprintln!("Parameter layout timings {}", timings["renderMs"]);
            eprintln!(
                "Parameter viewport · {total} declared · {} controls",
                control_count()
            );
            if std::env::var("OXITONE_PREVIEW_CAPTURE_INSPECT").as_deref() == Ok("profile") {
                return true;
            }
            self.revision = doc.revision;
            if !dense {
                self.step = 14;
            }
        }
        assert_eq!(doc.revision, self.revision);
        // Keyboard scrolling changes the offset synchronously. The virtual
        // list installs its hit targets on the next actual GPUI paint, which
        // may be later than the next capture tick in a background window.
        let edge = match self.step {
            1 | 12 | 23 => Some(("plugin:4095", -state.scroll.max_offset().y)),
            2 | 27 => Some(("plugin:0", px(0.))),
            _ => None,
        };
        if let Some((key, expected)) = edge {
            assert!(state.focus.is_focused(window), "lost focus before {key}");
            assert!(state.scroll.max_offset().y > px(0.));
            assert_eq!(
                state.scroll.offset().y,
                expected,
                "failed to scroll to {key}"
            );
            if !state.parameter_bounds.borrow().contains_key(key) {
                assert!(
                    self.paint_wait < 4,
                    "missing {key} after scrolling to {expected:?}"
                );
                self.paint_wait += 1;
                eprintln!("Waiting for parameter paint · {key} · {expected:?}");
                return false;
            }
            self.paint_wait = 0;
        }
        eprintln!("Parameter browser · step {}", self.step);
        match self.step {
            0 => {
                assert_eq!(total, 4096);
                assert!((1..48).contains(&control_count()));
                hit("0");
                press("end", window, cx);
            }
            1 => {
                hit("4095");
                assert!(control_count() < 48);
                press("home", window, cx);
            }
            2 => {
                hit("0");
                press("cmd-f", window, cx);
            }
            3 => {
                assert!(state.find_focused(window, cx));
                type_query(window, cx, "dense 4095");
            }
            4 => {
                assert_eq!(state.visible_parameters().len(), 1);
                assert_eq!(control_count(), 1);
                self.position = hit("4095");
                pointer(window, self.position, 0, cx);
            }
            5 => {
                assert!(view.read(cx).document.plugin.gesture.is_some());
                self.position.x += px(20.);
                pointer(window, self.position, 1, cx);
            }
            6 => {
                assert_ne!(info.parameters.last().unwrap().value, 0.375);
                press("escape", window, cx);
            }
            7 => {
                assert_eq!(info.parameters.last().unwrap().value, 0.375);
                assert!(view.read(cx).document.plugin.gesture.is_none());
                assert!(state.find.is_some());
                pointer(window, self.position, 2, cx);
            }
            8 => press("escape", window, cx),
            9 => {
                assert!(state.find.is_none());
                click("filter:Automated");
            }
            10 => {
                assert!(state.filter == ParameterFilter::Automated);
                assert!(state.visible_parameters().is_empty());
                click("filter:In source");
            }
            11 => {
                assert!(state.filter == ParameterFilter::Source);
                // The fixture supplies an explicit full-state capture. Source
                // values can span multiple screens even after filtering.
                assert_eq!(
                    state.visible_parameters().len(),
                    info.parameters
                        .iter()
                        .filter(|p| !p.host && p.explicit)
                        .count()
                );
                press("end", window, cx);
            }
            12 => {
                hit("4095");
                click("filter:All");
            }
            13 => {
                assert_eq!(state.visible_parameters().len(), 4096);
                assert_eq!(state.scroll.offset().y, px(0.));
            }
            14 if dense && !self.arming_complete => {
                self.arming_complete = super::arming::step(self.arm_step, panel, window, cx);
                self.arm_step += 1;
                if self.arming_complete
                    && std::env::var("OXITONE_PREVIEW_CAPTURE_INSPECT").as_deref() == Ok("armed")
                {
                    return Self::complete(total);
                }
                return false;
            }
            14 => click("nav:inspect"),
            15 => {
                assert!(state.tab == DetailTab::Parameters);
                assert!(state.scroll.max_offset().y > px(0.));
                press("end", window, cx);
            }
            16 => {
                assert_eq!(state.scroll.offset().y, -state.scroll.max_offset().y);
                click("filter:specs");
            }
            17 => {
                assert!(state.parameter_specs);
                let measured = state.list_scroll.0.borrow().last_item_size.unwrap();
                let row_height = if state.width >= 720. { 56. } else { 74. };
                let count = state.visible_parameters().len() as f32;
                assert_eq!(measured.contents.height, px(row_height * count));
                press("cmd-f", window, cx);
            }
            18 => {
                assert!(state.find_focused(window, cx));
                type_query(window, cx, if dense { "4095" } else { "osca.position" });
            }
            19 => {
                assert_eq!(state.visible_parameters().len(), 1);
                assert_eq!(state.scroll.offset().y, px(0.));
                type_query(window, cx, " missing");
            }
            20 => {
                assert!(state.visible_parameters().is_empty());
                press("escape", window, cx);
            }
            21 => {
                assert!(state.find.is_none());
                assert_eq!(state.visible_parameters().len(), info.parameters.len());
                if !dense {
                    return Self::complete(total);
                }
                click("nav:back");
            }
            22 => {
                assert!(state.tab == DetailTab::Panel);
                hit("0");
                press("end", window, cx);
            }
            23 => {
                hit("4095");
                super::stack::cover(view, panel, cx);
            }
            24 => super::stack::reveal(view, panel, cx),
            25 => {
                hit("4095");
                super::stack::close_cover(view, window, cx);
            }
            26 => press("home", window, cx),
            _ => {
                hit("0");
                eprintln!("Covered panel restored with keyboard focus");
                return Self::complete(total);
            }
        }
        self.step += 1;
        false
    }
    fn complete(n: usize) -> bool {
        eprintln!("Parameter browser verified · {n} parameters · original document");
        true
    }
}
