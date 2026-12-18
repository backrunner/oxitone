//! Drive both halves of the compressor time ruler with real pointer events.
use super::builtin::pointer;
use crate::{app::preview::Preview, plugin::panel::window::PluginWindow};
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    step: usize,
    revision: u64,
    before: f64,
    at: Point<Pixels>,
}

impl Smoke {
    pub(super) fn run(
        &mut self,
        view: &Entity<Preview>,
        panel: &Entity<PluginWindow>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let revision = view.read(cx).document.view.as_ref().unwrap().revision;
        let id = if self.step < 5 {
            "attackMs"
        } else {
            "releaseMs"
        };
        let center = |key: &str| panel.read(cx).parameter_bounds.borrow()[key].center();
        let current = || {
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
        };
        let key = format!("graph:{id}:");
        match self.step {
            0 => {
                self.revision = revision;
                if panel.read(cx).width < 720. {
                    let next = center("plot-next");
                    pointer(window, next, 0, cx);
                    pointer(window, next, 2, cx);
                }
            }
            1 | 5 => {
                assert_eq!(
                    revision, self.revision,
                    "changing charts never edits the detector"
                );
                self.at = center(&key);
                self.before = current();
                pointer(window, self.at, 0, cx);
            }
            2 | 6 => {
                let changes = view.read(cx).document.plugin.changes();
                assert_eq!(changes.len(), 1);
                assert_eq!(changes[0].parameter, id);
                self.at.x += px(15.);
                pointer(window, self.at, 1, cx);
            }
            3 | 7 => {
                assert_eq!(self.revision, revision);
                assert!(current() > self.before);
                assert!(f32::from(center(&key).x - self.at.x).abs() < 1.);
                pointer(window, self.at, 2, cx);
            }
            4 | 8 => {
                self.revision += 1;
                assert_eq!(self.revision, revision);
                assert!(current() > self.before);
                if self.step == 8 {
                    eprintln!("Attack and release time rulers verified");
                    return true;
                }
            }
            _ => unreachable!(),
        }
        self.step += 1;
        false
    }
}
