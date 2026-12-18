//! Real pointer regression for the mixer insert rack: drag-reorder, slot menu and click-open.
use super::pointer;
use crate::{
    app::preview::Preview,
    mixer::inserts::insert::{Surface, Zone},
    mixer::inserts::menu::Action,
    plugin::picker::Slot,
    workspace::windows::manager::{WindowBounds, WindowId},
};
use gpui::*;

#[derive(Default)]
pub struct Smoke {
    pub stage: u8,
    revision: u64,
    inputs: u8,
    delay: String,
    at: Point<Pixels>,
}
impl Smoke {
    /// Starts with a single reverb insert on `owner` and finishes with an empty chain.
    pub fn step(
        &mut self,
        owner: &str,
        reverb: &str,
        view: &Entity<Preview>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let chain = |cx: &App| -> Vec<String> {
            view.read(cx).project.as_ref().unwrap().snapshot.channels[0]
                .effect_chain
                .iter()
                .map(|e| e.instance_id.clone().unwrap())
                .collect()
        };
        let slot = |index: usize, cx: &App| {
            view.read(cx).document.mixer.insert.bounds.borrow()
                [&(Surface::Rack, owner.to_owned(), Zone::Insert(index))]
        };
        if self.stage == 3 && self.inputs < 3 {
            self.inputs += 1;
            match self.inputs {
                1 => {
                    let s = view.read(cx);
                    self.revision = s.document.view.as_ref().unwrap().revision;
                    let master = s.document.mixer.insert.bounds.borrow()
                        [&(Surface::Rack, "mix_master".to_owned(), Zone::Strip)];
                    self.at = point(master.center().x, slot(0, cx).top() - px(16.));
                    pointer(window, self.at, 0, cx);
                }
                2 => pointer(window, self.at, 2, cx),
                _ => view.update(cx, |s, cx| {
                    assert_eq!(
                        s.selected_scope, "mix_master",
                        "Master input row must line up with the instrument and open routing"
                    );
                    assert!(s.workspace.inspector_open);
                    assert_eq!(s.document.view.as_ref().unwrap().revision, self.revision);
                    s.workspace.inspector_open = false;
                    s.select_mixer(owner);
                    cx.notify();
                    eprintln!("Aligned master input routing passed without changing the document");
                }),
            }
            return false;
        }
        match self.stage {
            0 => view.update(cx, |s, cx| {
                s.choose_plugin(
                    Slot {
                        owner: owner.to_owned(),
                        target: "channelInsert".into(),
                        instance: None,
                        label: "Keys · Add effect".into(),
                    },
                    window,
                    cx,
                );
                let handle = s.document.view.as_ref().unwrap().plugins.iter();
                let handle = handle
                    .filter(|p| p.plugin_id == "oxitone.delay")
                    .map(|p| p.handle.clone())
                    .next()
                    .unwrap();
                s.select_library_plugin(handle);
                cx.notify();
            }),
            1 => {
                window.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
            }
            2 => {
                let ids = chain(cx);
                assert_eq!(ids.len(), 2);
                assert_eq!(ids[0], reverb, "Add appends after the existing insert");
                self.delay = ids[1].clone();
                view.update(cx, |s, cx| {
                    s.document.windows.hidden = false;
                    s.document.windows.set_bounds(
                        WindowId::Mixer,
                        WindowBounds {
                            x: 8.,
                            y: 8.,
                            width: 750.,
                            height: 680.,
                        },
                    );
                    s.document.windows.focus(WindowId::Mixer);
                    s.select_mixer(owner);
                    cx.notify();
                });
            }
            3 => {
                self.revision = view.read(cx).document.view.as_ref().unwrap().revision;
                self.at = slot(0, cx).center();
                pointer(window, self.at, 0, cx);
            }
            4 => {
                assert!(
                    view.read(cx).document.mixer.insert.drag.is_some(),
                    "rack slot press starts an insert drag"
                );
                let below = slot(1, cx);
                self.at = point(below.center().x, below.bottom() - px(2.));
                pointer(window, self.at, 1, cx);
            }
            5 => {
                let s = view.read(cx);
                let drag = s.document.mixer.insert.drag.as_ref().unwrap();
                assert!(drag.moved);
                assert_eq!(drag.destination(), Some(1), "dropping below the last slot");
                pointer(window, self.at, 2, cx);
            }
            6 => {
                let revision = view.read(cx).document.view.as_ref().unwrap().revision;
                assert_eq!(
                    revision,
                    self.revision + 1,
                    "one drag = one source revision"
                );
                assert_eq!(
                    chain(cx),
                    [self.delay.clone(), reverb.to_owned()],
                    "reorder keeps both instance identities"
                );
                self.at = slot(1, cx).center();
                for input in [
                    PlatformInput::MouseDown(MouseDownEvent {
                        position: self.at,
                        button: MouseButton::Right,
                        click_count: 1,
                        ..Default::default()
                    }),
                    PlatformInput::MouseUp(MouseUpEvent {
                        position: self.at,
                        button: MouseButton::Right,
                        click_count: 1,
                        ..Default::default()
                    }),
                ] {
                    crate::capture::pointer::dispatch(window, input, cx);
                }
            }
            7 => view.update(cx, |s, cx| {
                let menu = s.document.mixer.insert.menu.as_ref();
                assert_eq!(
                    menu.map(|m| (m.owner.as_str(), m.index)),
                    Some((owner, Some(1))),
                    "right click opens the slot menu"
                );
                s.insert_menu_action(Action::Remove, window, cx);
                cx.notify();
            }),
            8 => {
                assert_eq!(chain(cx), std::slice::from_ref(&self.delay));
                self.at = slot(0, cx).center();
                pointer(window, self.at, 0, cx);
            }
            9 => pointer(window, self.at, 2, cx),
            10 => {
                let s = view.read(cx);
                assert!(s.document.mixer.insert.drag.is_none());
                assert!(
                    s.plugin_windows.contains_key(&self.delay),
                    "click without movement opens the insert"
                );
                view.update(cx, |s, cx| {
                    let panel = s.plugin_windows[&self.delay].entity_id().as_u64();
                    s.close_internal(WindowId::Plugin(panel), window, cx);
                    s.remove_plugin_slot(&Slot {
                        owner: owner.to_owned(),
                        target: "channelInsert".into(),
                        instance: Some(self.delay.clone()),
                        label: "".into(),
                    });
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
