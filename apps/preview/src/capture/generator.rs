//! Native UI checks with a static generator manifest. Never inspect a
//! provider, connect to a server, submit a generation job or commit a take.
mod output;
use super::plugins::builtin::pointer;
use crate::{
    app::preview::Preview, generator::state::GeneratorInputTarget as Target,
    workspace::windows::manager::WindowId,
};
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    mode: String,
    stage: usize,
    revision: u64,
    pub(super) complete: bool,
}

fn key(w: &mut Window, cx: &mut App, s: &'static str) {
    w.dispatch_keystroke(Keystroke::parse(s).unwrap(), cx);
}

fn text(w: &mut Window, cx: &mut App, value: &str) {
    for ch in value.chars() {
        w.dispatch_keystroke(
            Keystroke {
                key: if ch == ' ' {
                    "space".into()
                } else {
                    ch.to_string()
                },
                modifiers: Modifiers::none(),
                key_char: Some(ch.to_string()),
            },
            cx,
        );
    }
}

impl Smoke {
    pub fn new() -> Option<Self> {
        let mode = std::env::var("OXITONE_PREVIEW_CAPTURE_GENERATOR").ok()?;
        Some(Self {
            mode,
            ..Self::default()
        })
    }

    fn open(&mut self, view: &Entity<Preview>, cx: &mut App) {
        view.update(cx, |s, cx| {
            let doc = s.document.view.as_ref().unwrap();
            self.revision = doc.revision;
            assert!(doc.generator_takes.is_empty() && doc.generator_jobs.is_empty());
            if self.mode.starts_with("empty") {
                assert!(doc.generators.is_empty());
            } else {
                let g = &doc.generators[0];
                assert_eq!(g.generator_id, "oxitone.ace-music-v1");
                assert_eq!(g.actions.len(), 3);
            }
            if self.mode == "takes" {
                output::seed(s);
            } else if self.mode == "jobs" {
                output::seed_jobs(s);
            }
            s.open_generator_for_arrangement(false);
            let id = WindowId::Generators;
            let mut b = s.document.windows.state(id).bounds;
            if let Ok(size) = std::env::var("OXITONE_PREVIEW_CAPTURE_PLUGIN_SIZE") {
                let (w, h) = size.split_once('x').unwrap();
                b.width = w.parse().unwrap();
                b.height = h.parse().unwrap();
            }
            b.x = 80.;
            b.y = 22.;
            s.document.windows.set_bounds(id, b);
            s.document.generators.areas = Some(Default::default());
            cx.notify();
        });
    }

    pub fn step(&mut self, view: &Entity<Preview>, w: &mut Window, cx: &mut App) {
        if self.complete || !view.read(cx).document_ready() {
            return;
        }
        if self.stage == 0 {
            self.open(view, cx);
            super::panel_frames::begin();
            self.stage = 1;
            return;
        }
        let s = view.read(cx);
        let doc = s.document.view.as_ref().unwrap();
        assert_eq!(doc.revision, self.revision);
        assert!(!doc.modified);
        output::verify(s, &self.mode);
        assert!(!s.playback.playing && s.document.pending.is_none());
        assert_eq!(s.document.windows.front(), Some(WindowId::Generators));
        let ui = &s.document.generators;
        let desktop = s.document.windows.desktop.get();
        let frame = s.document.windows.bounds(WindowId::Generators);
        let rect = Bounds {
            origin: desktop.origin + point(px(frame.x), px(frame.y)),
            size: size(px(frame.width), px(frame.height)),
        };
        let area = |id: &str| {
            *ui.areas
                .as_ref()
                .unwrap()
                .borrow()
                .get(id)
                .unwrap_or_else(|| panic!("Missing {id}"))
        };
        let click = |id: &str| {
            let p = area(id).center();
            assert!(rect.contains(&p), "{id} at {p:?} outside {rect:?}");
            pointer(w, p, 0, cx);
            pointer(w, p, 2, cx);
        };
        for (name, b) in ui.areas.as_ref().unwrap().borrow().iter() {
            assert!(
                b.left() >= rect.left() && b.right() <= rect.right(),
                "{name} outside {rect:?} · {b:?}"
            );
        }
        let verify = |id: &str| {
            let g = s.active_generator().unwrap();
            assert_eq!(s.active_generator_action(g).unwrap().id, id);
        };
        let prompt = format!("generator-{:?}", Target::Field("prompt".into()));
        let values = || ui.field_values.values().next().unwrap();
        eprintln!("Generator panel · {} step {}", self.mode, self.stage);
        match (self.mode.as_str(), self.stage) {
            ("jobs", 1) => click("jobs"),
            ("jobs", _) => {
                assert!(rect.contains(&area("cancel:job-0").center()));
                self.complete = true;
            }
            ("takes", 1) => click("takes"),
            ("takes", 2) => {
                output::visible(s, output::COUNT - 1);
                output::drag_to_end(s, w, cx);
            }
            ("takes", 3) => {
                output::visible(s, 0);
                click("takes");
            }
            ("takes", _) => {
                output::visible(s, output::COUNT - 1);
                self.complete = true;
            }
            ("empty", _) => {
                assert!(!ui.adding_mcp);
                self.complete = true;
            }
            ("empty-connect" | "empty-stdio", 1) => click("connect"),
            ("empty-stdio", 2) => click("transport:stdio"),
            ("empty-connect" | "empty-stdio", _) => {
                assert!(ui.adding_mcp);
                assert_eq!(
                    ui.mcp_transport,
                    if self.mode == "empty-stdio" {
                        "stdio"
                    } else {
                        "http"
                    }
                );
                self.complete = true;
            }
            ("large", 1) => {
                assert!(ui.areas.as_ref().unwrap().borrow().len() < 48);
                click("options:choice0");
            }
            ("large", 2) => {
                assert!(ui.areas.as_ref().unwrap().borrow().len() <= 112);
                assert!(ui.picker.is_some());
                key(w, cx, "escape");
            }
            ("large", 3) => {
                assert!(ui.picker.is_none());
                click("options:choice0");
            }
            ("large", 4) => click("select:choice0:Option 03"),
            ("large", 5) => {
                assert_eq!(values()["choice0"], "Option 03");
                assert!(ui.picker.is_none());
                assert!(ui.areas.as_ref().unwrap().borrow().len() < 48);
                click("options:choice0");
            }
            ("large", 6) => key(w, cx, "end"),
            ("large", 7) => {
                assert!(ui
                    .areas
                    .as_ref()
                    .unwrap()
                    .borrow()
                    .contains_key("select:choice0:Option 64"));
                key(w, cx, "enter");
            }
            ("large", _) => {
                assert_eq!(values()["choice0"], "Option 64");
                assert!(ui.picker.is_none());
                self.complete = true;
            }
            ("destination", 1) => click("destination"),
            ("destination", 2) => {
                assert!(ui.picker.is_some());
                key(w, cx, "down");
                key(w, cx, "enter");
            }
            ("destination", 3) => {
                assert_eq!(s.effective_target_track(), Some(0));
                click("destination");
            }
            ("destination", 4) => click("track:0"),
            ("destination", 5) => {
                assert_eq!(s.effective_target_track(), None);
                click("destination");
            }
            ("destination", _) => {
                assert!(ui.picker.is_some());
                self.complete = true;
            }
            ("split", 1) => click("action:split_stems"),
            ("split", 2) => click("select:mode:4-stem"),
            ("split", _) => {
                verify("split_stems");
                assert_eq!(values()["mode"], "4-stem");
                self.complete = true;
            }
            ("retake", 1) => click("action:retake_music"),
            ("retake", _) => {
                verify("retake_music");
                self.complete = true;
            }
            ("form", _) => {
                verify("generate_music");
                self.complete = true;
            }
            ("edit", 1) => click(&prompt),
            ("edit", 2) => {
                assert!(s.generator_focused(w, cx));
                text(w, cx, "a b");
                key(w, cx, "shift-enter");
                text(w, cx, "中文");
            }
            ("edit", 3) => {
                assert!(s.generator_focused(w, cx));
                key(w, cx, "enter");
            }
            ("edit", 4) => {
                assert!(ui.active_input.is_none());
                assert_eq!(values()["prompt"], "a b\n中文");
                click(&prompt);
            }
            ("edit", 5) => {
                text(w, cx, "discard");
                key(w, cx, "escape");
            }
            ("edit", 6) => {
                assert!(ui.active_input.is_none());
                assert_eq!(values()["prompt"], "a b\n中文");
                let d = (area("toggle:instrumental").bottom() - ui.scroll.bounds().bottom()
                    + px(4.))
                .max(px(0.));
                ui.scroll.set_offset(point(px(0.), -d));
                view.update(cx, |_, cx| cx.notify());
            }
            ("edit", 7) => click("toggle:instrumental"),
            ("edit", 8) => {
                assert_eq!(values()["instrumental"], true);
                click("action:retake_music");
            }
            ("edit", 9) => {
                verify("retake_music");
                assert_eq!(ui.scroll.offset().y, px(0.));
                click("action:generate_music");
            }
            ("edit", _) => {
                verify("generate_music");
                assert_eq!(values()["prompt"], "a b\n中文");
                self.complete = true;
            }
            _ => panic!("unknown generator capture"),
        }
        if self.complete {
            let timings = super::panel_frames::finish();
            eprintln!("Generator paint timings {timings}");
            eprintln!("Generator form verified · no jobs · unchanged project");
        }
        self.stage += 1;
    }
}
