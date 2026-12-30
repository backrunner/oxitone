//! Opt-in panel capture and real pointer/source regression on a disposable project.
use crate::{
    app::preview::Preview, document::wire::DocumentOperation, plugin::panel::window::PluginWindow,
};
use gpui::*;

#[derive(Default)]
pub struct Smoke {
    stage: u8,
    panel: Option<Entity<PluginWindow>>,
    at: Point<Pixels>,
    revision: u64,
    value: f64,
    settled: u8,
    synth: crate::capture::plugins::synth::Smoke,
    graph: crate::capture::plugins::graph::Smoke,
    sections: super::sections::Smoke,
    edits: super::panel_edit::Smoke,
    resizing: super::resizing::Smoke,
    bank: super::bank::Smoke,
    #[cfg(target_os = "macos")]
    inspector: super::inspector::Smoke,
}
impl Smoke {
    pub fn verify_toolbar(&self, cx: &App) {
        let Some(panel) = &self.panel else { return };
        super::panel::verify(panel, cx);
    }

    pub fn complete(&self) -> bool {
        self.stage == 24
    }
    pub fn step(&mut self, mode: &str, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        if self.complete() || !view.read(cx).document_ready() {
            return;
        }
        // A cold document can be ready before its first workspace layout.
        // Opening then would bypass both laptop fitting and gallery placement.
        if self.stage == 0 {
            let desktop = view.read(cx).document.windows.desktop.get().size;
            if desktop.width <= px(0.) || desktop.height <= px(0.) {
                return;
            }
        }
        if self.stage == 1 && self.settled < 4 {
            self.settled += 1;
            return;
        }
        eprintln!("Builtin panel capture · {mode} · stage {}", self.stage);
        if self.stage == 0 {
            #[cfg(target_os = "macos")]
            self.inspector.begin();
            self.panel = super::panel::open(view, mode, cx);
            self.stage = 1;
            return;
        }
        let panel = self.panel.as_ref().unwrap().clone();
        // The document may be ready one frame before GPUI has displayed the
        // accepted graph. Never send the next click to the disabled old layout.
        let owner = view.read(cx);
        assert!(
            owner.plugin_windows.values().any(|p| p == &panel),
            "panel closed during capture"
        );
        let state = panel.read(cx);
        if !std::sync::Arc::ptr_eq(&state.project, owner.project.as_ref().unwrap())
            || (mode.starts_with("graph-") && !state.editable)
        {
            return;
        }
        #[cfg(target_os = "macos")]
        if self.inspector.active {
            if self.inspector.step(view, &panel, window, cx) {
                self.stage = 24;
            }
            return;
        }
        if std::env::var_os("OXITONE_PREVIEW_CAPTURE_RESIZE").is_some()
            && !self.resizing.step(view, &panel, window, cx)
        {
            return;
        }
        if matches!(mode, "instrument" | "effect") {
            if std::env::var_os("OXITONE_PREVIEW_CAPTURE_PANEL_EDITS").is_some() {
                if self.edits.step(view, &panel, window, cx) {
                    self.stage = 24;
                }
                return;
            }
            if std::env::var_os("OXITONE_PREVIEW_CAPTURE_BANK").is_some()
                && !self.bank.step(view, &panel, window, cx)
            {
                return;
            }
            if self.sections.step(view, &panel, window, cx) {
                self.stage = 24;
            }
            return;
        }
        if mode == "analyzer" {
            if view
                .read(cx)
                .visualizers
                .state(&panel.read(cx).identity)
                .is_some_and(|s| s.ready_for_capture())
                && self.sections.step(view, &panel, window, cx)
            {
                eprintln!("Live analyzer signal verified");
                self.stage = 24;
            }
            return;
        }
        if mode.starts_with("graph-") {
            if self.graph.step(view, &panel, window, cx) {
                self.stage = 24;
            }
            return;
        }
        if mode == "synth" {
            if self.synth.step(view, &panel, window, cx) {
                self.stage = 24;
            }
            return;
        }
        let get_value = |cx: &App| {
            view.read(cx).project.as_ref().unwrap().snapshot.channels[0].effect_chain[0].parameters
                ["cutoffHz"]
        };
        match self.stage {
            1 => {
                self.value = get_value(cx);
                self.revision = view.read(cx).document.view.as_ref().unwrap().revision;
                self.at = panel.read(cx).parameter_bounds.borrow()["plugin:cutoffHz"].center();
                eprintln!(
                    "Cutoff bounds {:?}; target {:?}",
                    panel.read(cx).parameter_bounds.borrow()["plugin:cutoffHz"],
                    view.read(cx)
                        .plugin_configuration_target(&panel.read(cx).target)
                );
                pointer(window, self.at, 0, cx);
            }
            2 => {
                assert!(
                    view.read(cx).document.plugin.gesture.is_some(),
                    "knob must be hit through GPUI"
                );
                self.at.y -= px(36.);
                pointer(window, self.at, 1, cx);
            }
            3 => {
                let s = view.read(cx);
                assert_eq!(s.document.view.as_ref().unwrap().revision, self.revision);
                let d = panel.read(cx).details.as_ref().unwrap();
                assert!(
                    d.parameters
                        .iter()
                        .find(|p| p.spec.id == "cutoffHz")
                        .unwrap()
                        .value
                        > self.value
                );
                pointer(window, self.at, 2, cx);
            }
            4 => {
                assert!(get_value(cx) > self.value);
                let s = view.read(cx);
                assert_eq!(
                    s.document.view.as_ref().unwrap().revision,
                    self.revision + 1
                );
                assert_eq!(
                    s.project.as_ref().unwrap().snapshot.channels[1].effect_chain[0].parameters
                        ["cutoffHz"],
                    self.value,
                    "shared preset edit is local to this instance"
                );
                window.dispatch_keystroke(Keystroke::parse("cmd-z").unwrap(), cx);
            }
            5 => {
                assert_eq!(get_value(cx), self.value);
                window.dispatch_keystroke(Keystroke::parse("cmd-shift-z").unwrap(), cx);
            }
            6 => {
                assert!(get_value(cx) > self.value);
                self.revision = view.read(cx).document.view.as_ref().unwrap().revision;
                self.at = panel.read(cx).parameter_bounds.borrow()["plugin:cutoffHz"].center();
                pointer(window, self.at, 0, cx);
            }
            7 => {
                self.at.y -= px(20.);
                pointer(window, self.at, 1, cx);
            }
            8 => {
                window.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            }
            9 => {
                assert!(view.read(cx).document.plugin.gesture.is_none());
                pointer(window, self.at, 2, cx);
            }
            10 => {
                assert_eq!(
                    view.read(cx).document.view.as_ref().unwrap().revision,
                    self.revision
                );
                self.at = panel.read(cx).parameter_bounds.borrow()["host:mix"].center();
                pointer(window, self.at, 0, cx);
            }
            11 => {
                assert!(view.read(cx).document.plugin.gesture.is_some());
                let rail = panel.read(cx).parameter_bounds.borrow()["host:mix"]
                    .size
                    .width;
                self.at.x -= rail * 0.3;
                pointer(window, self.at, 1, cx);
            }
            12 => {
                pointer(window, self.at, 2, cx);
            }
            13 => {
                let s = view.read(cx);
                let effect = &s.project.as_ref().unwrap().snapshot.channels[0].effect_chain[0];
                assert_eq!(effect.mix, Some(0.7));
                assert!(!effect.parameters.contains_key("mix"));
                self.at = panel.read(cx).parameter_bounds.borrow()["host:bypass"].center();
                pointer(window, self.at, 0, cx);
            }
            14 => {
                pointer(window, self.at, 2, cx);
            }
            15 => {
                assert_eq!(
                    view.read(cx).project.as_ref().unwrap().snapshot.channels[0].effect_chain[0]
                        .bypass,
                    Some(true)
                );
                view.update(cx, |s, cx| {
                    s.document_request(DocumentOperation::Save);
                    cx.notify();
                });
            }
            16 => {
                assert!(!view.read(cx).document.view.as_ref().unwrap().modified);
                assert!(!panel.read(cx).plots.is_empty());
                self.revision = view.read(cx).document.view.as_ref().unwrap().revision;
                self.at = panel.read(cx).parameter_bounds.borrow()["plugin:cutoffHz"].center();
                pointer(window, self.at, 0, cx);
            }
            17 => {
                assert!(view.read(cx).document.plugin.gesture.is_some());
                pointer(window, self.at, 2, cx);
            }
            18 => {
                let s = view.read(cx);
                assert_eq!(s.document.view.as_ref().unwrap().revision, self.revision);
                assert!(!s.document.view.as_ref().unwrap().modified);
                eprintln!("Builtin panel editing passed: hit-tested knob, projected graph, instance isolation, Undo/Redo, Escape, Mix, bypass, Save and no-op click");
                self.stage = 24;
                return;
            }
            _ => {}
        }
        self.stage += 1;
    }
}
pub(crate) fn pointer(window: &Window, at: Point<Pixels>, kind: u8, cx: &App) {
    crate::capture::pointer::dispatch(
        window,
        match kind {
            0 => PlatformInput::MouseDown(MouseDownEvent {
                position: at,
                ..Default::default()
            }),
            1 => PlatformInput::MouseMove(MouseMoveEvent {
                position: at,
                pressed_button: Some(MouseButton::Left),
                ..Default::default()
            }),
            _ => PlatformInput::MouseUp(MouseUpEvent {
                position: at,
                ..Default::default()
            }),
        },
        cx,
    );
}
