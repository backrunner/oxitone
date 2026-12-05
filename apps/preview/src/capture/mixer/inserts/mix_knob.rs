//! Real pointer check of the Chain wet/dry knob: a vertical drag is one revision, and the
//! knob menu's "Create automation clip" binds the mix and opens the Automation editor.
use super::Phase::{Down, Move, Up};
use crate::{app::preview::Preview, mixer::inserts::menu::Action};
use gpui::*;
use oxitone_core::wire::ParameterScope;

#[derive(Default)]
pub struct Smoke {
    stage: u8,
    revision: u64,
    mix: f64,
    at: Point<Pixels>,
}
impl Smoke {
    /// Returns true once the knob edit and the automation clip are accepted.
    pub fn step(
        &mut self,
        owner: &str,
        view: &Entity<Preview>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let first = |cx: &App| {
            let s = view.read(cx);
            let effect = s.project.as_ref().unwrap().snapshot.channels[0].effect_chain[0].clone();
            (effect.instance_id.unwrap(), effect.mix.unwrap_or(1.))
        };
        let knob =
            |cx: &App| view.read(cx).document.mixer.bounds.borrow()[&format!("{owner}-mix-0")];
        let revision = view.read(cx).document.view.as_ref().unwrap().revision;
        match self.stage {
            0 => {
                (self.revision, self.mix) = (revision, first(cx).1);
                self.at = knob(cx).center();
                super::pointer(window, self.at, Down(MouseButton::Left), cx);
            }
            1 => {
                assert!(
                    view.read(cx).document.plugin.gesture.is_some(),
                    "knob press starts a gesture"
                );
                self.at.y += px(36.);
                super::pointer(window, self.at, Move, cx);
            }
            2 => super::pointer(window, self.at, Up(MouseButton::Left), cx),
            3 => {
                assert_eq!(
                    revision,
                    self.revision + 1,
                    "one knob drag = one source revision"
                );
                let mix = first(cx).1;
                assert!(
                    mix < self.mix - 0.1 && mix >= 0.,
                    "dragging down lowers the mix: {mix}"
                );
                self.at = knob(cx).center();
                super::right_click(window, self.at, cx);
            }
            4 => view.update(cx, |s, cx| {
                let menu = s.document.mixer.insert.menu.as_ref().unwrap();
                assert!(
                    menu.mix && menu.index == Some(0),
                    "right click on the knob opens its menu"
                );
                s.insert_menu_action(Action::Automate, window, cx);
                cx.notify();
            }),
            5 => {
                assert_eq!(
                    revision,
                    self.revision + 2,
                    "one automation clip = one source revision"
                );
                let instance = first(cx).0;
                let s = view.read(cx);
                let snapshot = &s.project.as_ref().unwrap().snapshot;
                let lane = snapshot
                    .automation
                    .iter()
                    .find(|lane| {
                        lane.target.entity_id == instance
                            && lane.target.parameter_id == "mix"
                            && lane.target.scope == Some(ParameterScope::EffectHost)
                    })
                    .expect("typed host-mix lane");
                assert!(snapshot
                    .tracks
                    .iter()
                    .any(|t| t.name.as_deref().is_some_and(|n| n.ends_with(" mix"))));
                assert!(s.document.automation.open, "the Automation editor opens");
                assert_eq!(s.document.automation.selected.as_ref(), Some(&lane.id));
                view.update(cx, |s, cx| {
                    s.document.automation.open = false;
                    s.document.windows.hidden = true;
                    cx.notify();
                });
                return true;
            }
            _ => unreachable!(),
        }
        self.stage += 1;
        false
    }
}
