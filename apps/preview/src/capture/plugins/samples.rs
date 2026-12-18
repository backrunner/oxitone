//! Exercise source-backed sampler and drum controls with real pointer events.
use super::builtin::pointer;
use crate::{
    app::preview::Preview, document::wire::DocumentOperation, plugin::panel::window::PluginWindow,
};
use gpui::*;

#[derive(Default)]
pub struct Smoke {
    stage: u8,
    at: Point<Pixels>,
    revision: u64,
    before: [f64; 4],
    after: [f64; 4],
}

impl Smoke {
    pub fn step(
        &mut self,
        view: &Entity<Preview>,
        panel: &Entity<PluginWindow>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let state = panel.read(cx);
        let kit = state.details.as_ref().unwrap().info.descriptor.plugin_id == "oxitone.drumkit";
        let compact = state.width < 720.;
        let revision = |cx: &App| view.read(cx).document.view.as_ref().unwrap().revision;
        let values = |cx: &App| {
            let ids = if kit {
                ["kick.level", "tone", "", ""]
            } else {
                ["start", "amp.decay", "amp.sustain", "rootKey"]
            };
            ids.map(|id| {
                if id.is_empty() {
                    0.
                } else {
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
                }
            })
        };
        let click = |at, window: &mut Window, cx: &mut App| {
            pointer(window, at, 0, cx);
            pointer(window, at, 2, cx);
        };
        let plot = |name: &str, window: &mut Window, cx: &mut App| {
            let at = panel.read(cx).parameter_bounds.borrow()[name].center();
            click(at, window, cx);
        };
        match self.stage {
            0 => {
                self.revision = revision(cx);
                self.before = values(cx);
                if kit {
                    if compact {
                        plot("plot-next", window, cx);
                    }
                } else {
                    assert_eq!(self.before[3], 60.);
                    let keys = state.parameter_bounds.borrow()["sample-root"];
                    let at = keys.origin
                        + point(keys.size.width * (42.5 / 75.), keys.size.height * 0.85);
                    click(at, window, cx);
                }
            }
            1 | 5 => {
                if self.stage == 1 && !kit {
                    assert_eq!(values(cx)[3], 72., "C5 on the root keyboard");
                    self.revision += 1;
                }
                assert_eq!(revision(cx), self.revision);
                let key = match (kit, self.stage) {
                    (true, 1) => "graph::kick.level",
                    (true, _) => "graph::tone",
                    (false, 1) => "graph:start:",
                    (false, _) => "graph:amp.decay:amp.sustain",
                };
                self.at = state.parameter_bounds.borrow()[key].center();
                pointer(window, self.at, 0, cx);
            }
            2 | 6 => {
                assert!(view.read(cx).document.plugin.gesture.is_some());
                self.at += if kit {
                    point(px(0.), px(-11.))
                } else if self.stage == 2 {
                    point(px(36.), px(0.))
                } else {
                    point(px(26.), px(-11.))
                };
                pointer(window, self.at, 1, cx);
            }
            3 | 7 => {
                let projected = values(cx);
                let i = usize::from(self.stage == 7);
                assert!(
                    projected[i] > self.before[i],
                    "projection {projected:?} from {:?}",
                    self.before
                );
                if i == 1 && !kit {
                    assert!(projected[2] > self.before[2]);
                }
                assert_eq!(revision(cx), self.revision);
                pointer(window, self.at, 2, cx);
            }
            4 => {
                self.revision += 1;
                assert_eq!(revision(cx), self.revision);
                self.before = values(cx);
                if !kit && compact {
                    plot("plot-next", window, cx);
                }
            }
            8 => {
                assert_eq!(revision(cx), self.revision + 1);
                self.after = values(cx);
                assert!(self.after[1] > self.before[1]);
                window.dispatch_keystroke(Keystroke::parse("cmd-z").unwrap(), cx);
            }
            9 => {
                assert_eq!(values(cx), self.before);
                window.dispatch_keystroke(Keystroke::parse("cmd-shift-z").unwrap(), cx);
            }
            10 => {
                assert_eq!(values(cx), self.after);
                if compact {
                    plot("plot-prev", window, cx);
                }
            }
            11 => {
                assert_eq!(state.compact_plot, 0);
                view.update(cx, |owner, cx| {
                    owner.document_request(DocumentOperation::Save);
                    cx.notify();
                });
            }
            12 => {
                assert!(!view.read(cx).document.view.as_ref().unwrap().modified);
                eprintln!(
                    "Graph editing passed: sample controls, projection, atomic Undo/Redo and Save"
                );
                return true;
            }
            _ => unreachable!(),
        }
        self.stage += 1;
        false
    }
}
