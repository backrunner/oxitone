//! Follow native control bounds in the inspector. The fixture has eight distinct user buses.
use super::{pointer, Phase};
use crate::{
    app::preview::Preview,
    mixer::{
        model::strips,
        routing::picker::{Kind, DESTINATION_HEIGHT},
    },
    workspace::layout::EditorMode,
};
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    stage: u8,
    revision: u64,
    destination: String,
    returned: String,
    at: Point<Pixels>,
    followed: bool,
    revealed: bool,
}
impl Smoke {
    pub(super) fn complete(&self) -> bool {
        self.stage == 24
    }

    pub(super) fn step(&mut self, view: &Entity<Preview>, w: &mut Window, cx: &mut App) {
        let current = view.read(cx);
        let snapshot = &current.project.as_ref().unwrap().snapshot;
        let current_revision = current.document.view.as_ref().unwrap().revision;
        let click = |kind: Kind, row: Option<usize>| {
            let header = current.workspace.route_anchors[kind as usize].get();
            assert!(header.size.width > px(60.));
            let mut at = header.center();
            if let Some(i) = row {
                at.y = header.bottom() + px((i as f32 + 0.5) * DESTINATION_HEIGHT);
            }
            assert!(current.workspace.inspector.bounds().contains(&at));
            pointer(w, at, Phase::Down(MouseButton::Left), cx);
            pointer(w, at, Phase::Up(MouseButton::Left), cx);
        };
        match self.stage {
            0 => {
                let id = snapshot.channels[0].id.clone();
                let buses: Vec<_> = strips(current.project.as_ref().unwrap())
                    .iter()
                    .filter(|s| !s.instrument && s.id != "mix_master")
                    .collect();
                assert_eq!(buses.len(), 8);
                self.revision = current_revision;
                self.destination = buses[0].id.clone();
                self.returned = buses[7].id.clone();
                view.update(cx, |this, cx| {
                    this.document.windows.hidden = true;
                    this.document.show_code = false;
                    this.workspace.mode = EditorMode::Mixer;
                    this.workspace.inspector_open = true;
                    this.select_mixer(&id);
                    cx.notify();
                });
            }
            1 | 3 => {
                assert!(current.workspace.route_picker.is_none());
                click(Kind::Output, None);
            }
            2 => {
                assert_eq!(current.workspace.route_picker, Some(Kind::Output));
                w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            }
            4 => {
                assert_eq!(current.workspace.route_picker, Some(Kind::Output));
                assert_eq!(current_revision, self.revision);
                click(Kind::Output, Some(0));
            }
            5 => {
                assert_eq!(current_revision, self.revision + 1);
                assert_eq!(snapshot.channels[0].mixer_channel_id, self.destination);
                assert!(current.workspace.route_picker.is_none());
            }
            6 => click(Kind::Send, None),
            7 => {
                assert_eq!(current.workspace.route_picker, Some(Kind::Send));
                assert_eq!(current_revision, self.revision + 1);
                click(Kind::Send, Some(6));
            }
            8..=10 => {
                let bus = snapshot
                    .mixer_channels
                    .iter()
                    .find(|b| b.id == self.destination)
                    .unwrap();
                if self.stage == 9 {
                    assert!(bus.sends.is_empty());
                    w.dispatch_keystroke(Keystroke::parse("cmd-shift-z").unwrap(), cx);
                } else {
                    assert_eq!(bus.sends.len(), 1);
                    assert_eq!(bus.sends[0].destination_id, self.returned);
                    assert_eq!(bus.sends[0].ratio, 0.5);
                    if self.stage == 8 {
                        assert_eq!(current_revision, self.revision + 2);
                        w.dispatch_keystroke(Keystroke::parse("cmd-z").unwrap(), cx);
                    }
                }
            }
            11 if !self.followed => {
                assert_eq!(current.selected_scope, snapshot.channels[0].id);
                let route = format!("send-{}-{}", self.destination, self.returned);
                let bounds = current.document.mixer.bounds.borrow();
                assert!(!bounds.contains_key(&format!("reveal-{route}")));
                let at = bounds[&format!("follow-{route}")].center();
                assert!(current.workspace.inspector.bounds().contains(&at));
                self.revision = current_revision;
                pointer(w, at, Phase::Down(MouseButton::Left), cx);
                pointer(w, at, Phase::Up(MouseButton::Left), cx);
                self.followed = true;
                return;
            }
            11 => {
                assert_eq!(current.selected_scope, self.returned);
                assert_eq!(current_revision, self.revision);
                view.update(cx, |s, cx| {
                    s.select_mixer(&self.destination);
                    cx.notify();
                });
            }
            12 | 15 => {
                let surface = if self.stage == 12 { "route" } else { "strip" };
                let key = format!("{surface}-send-{}-{}", self.destination, self.returned);
                let area = current.document.mixer.bounds.borrow()[&key];
                let viewport = if self.stage == 15 {
                    current.workspace.mixer.bounds()
                } else {
                    current.workspace.inspector.bounds()
                };
                assert_eq!(current.selected_scope, self.destination);
                assert_eq!(current_revision, self.revision);
                if self.stage == 15 && area.right() > viewport.right() && !self.revealed {
                    let key = format!("reveal-send-{}-{}", self.destination, self.returned);
                    let action = current.document.mixer.bounds.borrow()[&key].center();
                    assert!(current.workspace.inspector.bounds().contains(&action));
                    pointer(w, action, Phase::Down(MouseButton::Left), cx);
                    pointer(w, action, Phase::Up(MouseButton::Left), cx);
                    self.revealed = true;
                    eprintln!("Reveal offscreen send · rail {area:?} · bank {viewport:?}");
                    return;
                }
                self.at = area.center();
                assert!(
                    viewport.contains(&self.at),
                    "{surface} {area:?} in {viewport:?}"
                );
                pointer(w, self.at, Phase::Down(MouseButton::Left), cx);
                self.at.x += area.size.width * 0.32;
                assert!(viewport.contains(&self.at));
            }
            13 | 16 => {
                assert!(
                    current.document.mixer.gesture.is_some(),
                    "Send gesture at stage {}",
                    self.stage
                );
                pointer(w, self.at, Phase::Move, cx);
            }
            14 | 17 => {
                let gain = current.document.mixer.gesture.as_ref().unwrap().value;
                assert_eq!(gain, 1., "a send dragged past the rail stops at unity");
                assert_eq!(current_revision, self.revision);
                if self.stage == 14 {
                    w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
                    pointer(w, self.at, Phase::Up(MouseButton::Left), cx);
                } else {
                    pointer(w, self.at, Phase::Up(MouseButton::Left), cx);
                }
            }
            18 => {
                assert_eq!(current.selected_scope, self.destination);
                assert_eq!(current_revision, self.revision + 1);
                let bus = snapshot
                    .mixer_channels
                    .iter()
                    .find(|b| b.id == self.destination)
                    .unwrap();
                assert_eq!(bus.sends[0].ratio, 1.);
                assert!(!bus.sends[0].pre_fader.unwrap_or(false));
                let free = snapshot
                    .mixer_channels
                    .iter()
                    .find(|b| {
                        b.id != self.destination && b.id != "mix_master" && b.id != self.returned
                    })
                    .unwrap();
                let key = format!("strip-send-{}-{}", self.destination, free.id);
                let at = current.document.mixer.bounds.borrow()[&key].center();
                assert!(current.workspace.mixer.bounds().contains(&at));
                pointer(w, at, Phase::Down(MouseButton::Left), cx);
                pointer(w, at, Phase::Up(MouseButton::Left), cx);
            }
            19..=21 => {
                let bus = snapshot
                    .mixer_channels
                    .iter()
                    .find(|b| b.id == self.destination)
                    .unwrap();
                if self.stage == 19 {
                    assert_eq!(bus.sends.len(), 2);
                    assert_eq!(current_revision, self.revision + 2);
                } else {
                    assert_eq!(bus.sends.len(), 1);
                    if self.stage == 21 {
                        assert_eq!(bus.sends[0].ratio, 0.5);
                    } else {
                        assert_eq!(bus.sends[0].ratio, 1.);
                    }
                }
                let key = if self.stage == 21 {
                    "cmd-shift-z"
                } else {
                    "cmd-z"
                };
                w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            }
            22 => view.update(cx, |s, _| {
                s.document_request(crate::document::wire::DocumentOperation::Save);
            }),
            23 => {
                let doc = current.document.view.as_ref().unwrap();
                assert!(
                    !doc.modified
                        && doc.saved_revision >= 0
                        && doc.saved_revision as u64 == doc.revision
                );
                eprintln!(
                    "Routing picker smoke passed: output, Escape, follow eighth bus, both send rails, direct add, Undo, Redo and Save"
                )
            }
            _ => unreachable!(),
        }
        self.stage += 1;
    }
}
