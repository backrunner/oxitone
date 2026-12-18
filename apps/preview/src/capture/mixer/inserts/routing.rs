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
}
impl Smoke {
    pub(super) fn complete(&self) -> bool {
        self.stage == 13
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
            11 => view.update(cx, |s, _| {
                s.document_request(crate::document::wire::DocumentOperation::Save);
            }),
            12 => {
                let doc = current.document.view.as_ref().unwrap();
                assert!(
                    !doc.modified
                        && doc.saved_revision >= 0
                        && doc.saved_revision as u64 == doc.revision
                );
                eprintln!(
                    "Routing picker smoke passed: output, Escape, eighth bus, Undo, Redo and Save"
                )
            }
            _ => unreachable!(),
        }
        self.stage += 1;
    }
}
