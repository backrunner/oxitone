//! Real pointer review of the mixer Chain panel: drag-reorder, slot menu commands, Library
//! drops and the open menu left on screen for the UI review capture. Uses the fixture's
//! three Keys inserts.
mod long;
mod mix_knob;
mod plugin_drop;
mod routing;
use crate::{
    app::preview::Preview,
    mixer::inserts::insert::{Surface, Zone},
    mixer::inserts::menu::Action,
    workspace::layout::EditorMode,
};
use gpui::*;

#[derive(Default)]
pub struct Smoke {
    stage: u8,
    revision: u64,
    owner: String,
    ids: Vec<String>,
    at: Point<Pixels>,
    drop: plugin_drop::Smoke,
    knob: mix_knob::Smoke,
    long: long::Smoke,
    routing: routing::Smoke,
}
impl Smoke {
    pub fn complete(&self) -> bool {
        match std::env::var("OXITONE_PREVIEW_CAPTURE_INSERTS").as_deref() {
            Ok("long") => self.long.complete(),
            Ok("routing") => self.routing.complete(),
            Ok(_) => self.stage == 12,
            Err(_) => true,
        }
    }
    pub fn step(&mut self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        if self.complete() || !view.read(cx).document_ready() {
            return;
        }
        if std::env::var("OXITONE_PREVIEW_CAPTURE_INSERTS").is_ok_and(|s| s == "long") {
            return self.long.step(view, window, cx);
        }
        if std::env::var("OXITONE_PREVIEW_CAPTURE_INSERTS").is_ok_and(|s| s == "routing") {
            return self.routing.step(view, window, cx);
        }
        let chain = |cx: &App| -> Vec<(String, bool)> {
            view.read(cx).project.as_ref().unwrap().snapshot.channels[0]
                .effect_chain
                .iter()
                .map(|e| (e.instance_id.clone().unwrap(), e.bypass.unwrap_or(false)))
                .collect()
        };
        let row = |index: usize, cx: &App| {
            view.read(cx).document.mixer.insert.bounds.borrow()
                [&(Surface::Chain, self.owner.clone(), Zone::Insert(index))]
        };
        let revision = view.read(cx).document.view.as_ref().unwrap().revision;
        match self.stage {
            0 => {
                self.ids = chain(cx).into_iter().map(|(id, _)| id).collect();
                assert_eq!(self.ids.len(), 3, "fixture provides three Keys inserts");
                self.revision = revision;
                view.update(cx, |s, cx| {
                    self.owner = s.project.as_ref().unwrap().snapshot.channels[0].id.clone();
                    s.document.windows.hidden = true;
                    s.document.show_code = false;
                    s.workspace.mode = EditorMode::Mixer;
                    s.workspace.chain.open = true;
                    s.select_mixer(&self.owner);
                    cx.notify();
                });
            }
            1 => {
                let first = row(0, cx);
                self.at = point(first.center().x, first.top() + px(15.));
                pointer(window, self.at, Phase::Down(MouseButton::Left), cx);
            }
            2 => {
                let last = row(2, cx);
                self.at = point(last.right() - px(3.), last.top() + px(15.));
                pointer(window, self.at, Phase::Move, cx);
            }
            3 => {
                let s = view.read(cx);
                let drag = s.document.mixer.insert.drag.as_ref().unwrap();
                assert_eq!(drag.destination(), Some(2), "first insert moves to the end");
                pointer(window, self.at, Phase::Up(MouseButton::Left), cx);
            }
            4 => {
                assert_eq!(
                    revision,
                    self.revision + 1,
                    "one drag = one source revision"
                );
                let order: Vec<_> = chain(cx).into_iter().map(|(id, _)| id).collect();
                let ids = &self.ids;
                assert_eq!(order, [ids[1].clone(), ids[2].clone(), ids[0].clone()]);
                self.at = row(2, cx).center();
                right_click(window, self.at, cx);
            }
            5 => view.update(cx, |s, cx| {
                let menu = s.document.mixer.insert.menu.as_ref().unwrap();
                assert_eq!(menu.index, Some(2));
                s.insert_menu_action(Action::Bypass, window, cx);
                cx.notify();
            }),
            6 => {
                assert_eq!(revision, self.revision + 2);
                let bypass: Vec<_> = chain(cx).into_iter().map(|(_, b)| b).collect();
                assert_eq!(
                    bypass,
                    [false, true, true],
                    "menu Bypass toggles only its slot"
                );
            }
            7 => {
                let owner = self.owner.clone();
                if !self.drop.step(&owner, view, window, cx) {
                    return;
                }
            }
            8 => {
                let owner = self.owner.clone();
                if !self.knob.step(&owner, view, window, cx) {
                    return;
                }
            }
            9 => {
                view.update(cx, |s, _| {
                    s.document_request(crate::document::wire::DocumentOperation::Save)
                });
            }
            10 => {
                let doc = view.read(cx).document.view.as_ref().unwrap();
                assert!(
                    !doc.modified
                        && doc.saved_revision >= 0
                        && doc.saved_revision as u64 == doc.revision
                );
                self.at = row(2, cx).center();
                right_click(window, self.at, cx);
            }
            11 => {
                assert!(view.read(cx).document.mixer.insert.menu.is_some());
                eprintln!("Insert rack smoke passed: Chain drag-reorder, slot menu bypass, Library drop append/replace, mix knob drag and automation clip, one revision each");
            }
            _ => unreachable!(),
        }
        self.stage += 1;
    }
}

fn right_click(window: &Window, at: Point<Pixels>, cx: &App) {
    pointer(window, at, Phase::Down(MouseButton::Right), cx);
    pointer(window, at, Phase::Up(MouseButton::Right), cx);
}

enum Phase {
    Down(MouseButton),
    Move,
    Up(MouseButton),
}
fn pointer(window: &Window, position: Point<Pixels>, phase: Phase, cx: &App) {
    let input = match phase {
        Phase::Down(button) => PlatformInput::MouseDown(MouseDownEvent {
            position,
            button,
            click_count: 1,
            ..Default::default()
        }),
        Phase::Move => PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: Some(MouseButton::Left),
            ..Default::default()
        }),
        Phase::Up(button) => PlatformInput::MouseUp(MouseUpEvent {
            position,
            button,
            click_count: 1,
            ..Default::default()
        }),
    };
    crate::capture::pointer::dispatch(window, input, cx);
}
