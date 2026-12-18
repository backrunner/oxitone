//! Pointer regressions for the spectrum switch and the fixed-position selector menu.
use super::builtin::pointer;
use crate::{app::preview::Preview, plugin::panel::window::PluginWindow};
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    stage: u8,
    revision: u64,
    before: Bounds<Pixels>,
}

impl Smoke {
    pub(super) fn ready(
        &mut self,
        view: &Preview,
        panel: &PluginWindow,
        window: &Window,
        cx: &App,
    ) -> bool {
        let switch = panel.output_available();
        let tape = panel.device == crate::plugin::appearance::Device::Tape;
        if self.stage >= 3 || (!switch && !tape) {
            return true;
        }
        let revision = view.document.view.as_ref().unwrap().revision;
        let anchor = if tape {
            "surface:wow"
        } else {
            "output-spectrum"
        };
        let bounds = panel.parameter_bounds.borrow();
        let click = |id: &str| {
            let at = bounds[id].center();
            pointer(window, at, 0, cx);
            pointer(window, at, 2, cx);
        };
        match self.stage {
            0 => {
                self.revision = revision;
                self.before = bounds[anchor];
                click(if tape { "plugin:speed" } else { anchor });
            }
            1 => {
                assert_eq!(
                    bounds[anchor], self.before,
                    "opening a menu must not move the controls"
                );
                assert_eq!(revision, self.revision);
                if tape {
                    assert_eq!(panel.choice_open.as_deref(), Some("speed"));
                    click("choice:speed:0");
                } else {
                    assert!(panel.monitor.hidden);
                    click(anchor);
                }
            }
            2 => {
                assert_eq!(bounds[anchor], self.before);
                if tape {
                    assert_eq!(revision, self.revision + 1);
                    assert!(panel.choice_open.is_none());
                    let speed = panel
                        .details
                        .as_ref()
                        .unwrap()
                        .parameters
                        .iter()
                        .find(|p| p.spec.id == "speed")
                        .unwrap();
                    assert_eq!(speed.value, 0.);
                    eprintln!("Tape speed menu verified");
                } else {
                    assert!(!panel.monitor.hidden);
                    assert_eq!(revision, self.revision);
                    eprintln!("Output spectrum toggle verified");
                }
            }
            _ => unreachable!(),
        }
        self.stage += 1;
        false
    }
}
