//! Real pointer and shortcut regression against private throwaway project sources.
use super::builtin::pointer;
use crate::{
    app::preview::Preview,
    document::wire::DocumentOperation,
    plugin::{layout::synth::visibility::value, panel::window::PluginWindow},
};
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    plan: Vec<PanelStep>,
    index: usize,
    revision: u64,
    anchor: Option<(&'static str, Point<Pixels>)>,
    gesture: Option<(Point<Pixels>, f64, u8)>,
}

#[derive(Clone, Copy, Debug)]
enum PanelStep {
    Click(&'static str),
    Menu(&'static str, &'static str),
    Check(&'static str, f64),
    Drag(&'static str, &'static str),
    Undo,
    Redo,
    Save,
}

fn plan(id: &str, narrow: bool, pinned: bool) -> Vec<PanelStep> {
    use PanelStep::*;
    let mut steps = vec![];
    match id {
        "oxitone.bitwave" => {
            steps.extend([
                Menu("plugin:dutyA", "plugin:width"),
                Click("choice:dutyA:2"),
                Check("dutyA", 2.),
                Undo,
                Check("dutyA", 1.),
                Redo,
                Check("dutyA", 2.),
                Click("page:motion"),
            ]);
            if narrow {
                steps.push(Click("section-1"));
            }
            steps.extend([
                Drag("plugin:vibratoRate", "vibratoRate"),
                Click("page:color"),
                Drag("plugin:warmth", "warmth"),
            ]);
        }
        "oxitone.patina" => steps.extend([
            Menu("plugin:driveMode", "plugin:driveDb"),
            Click("choice:driveMode:2"),
            Check("driveMode", 2.),
            Undo,
            Check("driveMode", 0.),
            Redo,
            Check("driveMode", 2.),
            Drag("plugin:driveDb", "driveDb"),
        ]),
        "example.drums" => steps.push(Drag("plugin:kickTune", "kickTune")),
        "fixture.gain" => steps.push(Drag("plugin:gain", "gain")),
        "oxitone.wavetable" => {
            steps.push(Click("page:shaping"));
            if pinned {
                steps.push(Click("section-1"));
            }
            steps.extend([
                Click("choice:filter2.routing:2"),
                Check("filter2.routing", 2.),
                Undo,
                Check("filter2.routing", 0.),
                Redo,
                Check("filter2.routing", 2.),
                Drag("graph:filter2.cutoff:filter2.resonance", "filter2.cutoff"),
                Click("page:curves"),
                Drag("graph::lfo3.point1", "lfo3.point1"),
                Click("page:matrix"),
                Click("choice:mod.0.source:13"),
                Check("mod.0.source", 13.),
                Click("plugin:mod.0.target"),
                Click("choice:mod.0.target:1"),
                Check("mod.0.target", 1.),
                Click("plugin:mod.0.source"),
                Click("choice:mod.0.source:0"),
                Check("mod.0.source", 0.),
                Undo,
                Check("mod.0.source", 13.),
                Check("mod.0.target", 1.),
            ]);
        }
        "oxitone.pitch-shifter" => steps.extend([
            Check("mode", 0.),
            Click("choice:mode:1"),
            Check("mode", 1.),
            Drag("plugin:targetHz", "targetHz"),
            Click("choice:mode:2"),
            Check("mode", 2.),
            Undo,
            Check("mode", 1.),
            Redo,
            Check("mode", 2.),
            Drag("plugin:shiftHz", "shiftHz"),
        ]),
        "oxitone.saturator" => {
            if narrow {
                steps.push(Click("plugin:curve"));
            }
            steps.extend([Click("choice:curve:1"), Check("curve", 1.)]);
            if narrow {
                steps.push(Click("plugin:oversample"));
            }
            steps.extend([
                Click("choice:oversample:0"),
                Check("oversample", 0.),
                Undo,
                Check("oversample", 1.),
                Redo,
                Check("oversample", 0.),
            ]);
        }
        "oxitone.clipper" => {
            if narrow {
                steps.push(Click("plugin:mode"));
            }
            steps.extend([
                Click("choice:mode:0"),
                Check("mode", 0.),
                Undo,
                Check("mode", 1.),
                Redo,
                Check("mode", 0.),
            ]);
        }
        _ => panic!("no edit fixture for {id}"),
    }
    steps.push(Save);
    steps
}

impl Smoke {
    pub(super) fn step(
        &mut self,
        view: &Entity<Preview>,
        panel: &Entity<PluginWindow>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let state = panel.read(cx);
        let details = state.details.as_ref().unwrap();
        let doc = view.read(cx).document.view.as_ref().unwrap();
        if self.plan.is_empty() {
            let pinned = state.width < 1000. || state.height - state.keybed() < 640.;
            self.plan = plan(
                &details.info.descriptor.plugin_id,
                state.width < 720.,
                pinned,
            );
            self.revision = doc.revision;
        }
        let Some(&action) = self.plan.get(self.index) else {
            assert!(!doc.modified);
            super::readouts::measure(state, window);
            eprintln!("Panel edit verified · {} actions · saved", self.index);
            return true;
        };
        eprintln!("Panel action {} · {action:?}", self.index);
        let center = |key: &str| {
            state
                .parameter_bounds
                .borrow()
                .get(key)
                .unwrap_or_else(|| panic!("no hit target for {key} on {}", state.page))
                .center()
        };
        if let Some((key, anchor)) = self.anchor.take() {
            assert!(state.choice_open.is_some(), "menu did not open");
            assert_eq!(center(key), anchor, "opening a menu displaced {key}");
        }
        match action {
            PanelStep::Click(key) | PanelStep::Menu(key, _) => {
                if let PanelStep::Menu(_, anchor) = action {
                    self.anchor = Some((anchor, center(anchor)));
                }
                let pos = center(key);
                pointer(window, pos, 0, cx);
                pointer(window, pos, 2, cx);
            }
            PanelStep::Check(id, expected) => {
                assert_eq!(value(details, id), expected, "{id}");
                assert!(state.choice_open.is_none(), "menu did not close");
                if details.info.descriptor.plugin_id == "oxitone.pitch-shifter" {
                    let bounds = state.parameter_bounds.borrow();
                    for (mode, ids) in [
                        (0., &["semitones", "cents"][..]),
                        (1., &["sourceHz", "targetHz"]),
                        (2., &["shiftHz"]),
                    ] {
                        for id in ids {
                            assert_eq!(
                                bounds.contains_key(&format!("plugin:{id}")),
                                expected == mode,
                                "{id}"
                            );
                        }
                    }
                    assert!(bounds.contains_key("plugin:outputDb"));
                }
                super::readouts::measure(state, window);
            }
            PanelStep::Drag(key, id) => {
                let current = value(details, id);
                match self.gesture {
                    None => {
                        let pos = center(key);
                        self.gesture = Some((pos, current, 1));
                        self.revision = doc.revision;
                        pointer(window, pos, 0, cx);
                        return false;
                    }
                    Some((pos, old, 1)) => {
                        let moved = pos + point(px(28.), px(-18.));
                        self.gesture = Some((moved, old, 2));
                        pointer(window, moved, 1, cx);
                        return false;
                    }
                    Some((pos, old, 2)) => {
                        assert_eq!(doc.revision, self.revision);
                        assert_ne!(current, old, "preview {id}");
                        self.gesture = Some((pos, current, 3));
                        pointer(window, pos, 2, cx);
                        return false;
                    }
                    Some((_, edited, _)) => {
                        assert_eq!(doc.revision, self.revision + 1);
                        assert!((current - edited).abs() < 1e-5, "commit {id}");
                        self.gesture = None;
                    }
                }
            }
            PanelStep::Undo | PanelStep::Redo => {
                let shortcut = if matches!(action, PanelStep::Undo) {
                    "cmd-z"
                } else {
                    "cmd-shift-z"
                };
                window.dispatch_keystroke(Keystroke::parse(shortcut).unwrap(), cx);
            }
            PanelStep::Save => view.update(cx, |s, cx| {
                s.document_request(DocumentOperation::Save);
                cx.notify();
            }),
        }
        self.index += 1;
        false
    }
}
