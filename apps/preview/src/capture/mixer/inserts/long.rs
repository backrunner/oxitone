//! Exercise a duplicate plugin beyond the first viewport, then move it across viewports.
use super::{pointer, right_click, Phase};
use crate::{
    app::preview::Preview,
    document::wire::DocumentOperation,
    mixer::inserts::{
        insert::{Surface, Zone},
        menu::Action,
    },
    workspace::{
        layout::EditorMode,
        windows::manager::{WindowBounds, WindowId},
    },
};
use gpui::*;

#[derive(Default)]
pub struct Smoke {
    stage: u8,
    owner: String,
    instance: String,
    at: Point<Pixels>,
    offset: Pixels,
    revision: u64,
    destination: usize,
}

impl Smoke {
    pub fn complete(&self) -> bool {
        self.stage == 26
    }

    pub fn step(&mut self, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        let state = view.read(cx);
        let keys = state
            .project
            .as_ref()
            .unwrap()
            .snapshot
            .channels
            .iter()
            .find(|c| c.name.as_deref() == Some("Keys"))
            .unwrap();
        let chain = &keys.effect_chain;
        let lane = &state.workspace.chain;
        let revision = state.document.view.as_ref().unwrap().revision;
        let zone = |surface, zone| {
            state.document.mixer.insert.bounds.borrow()[&(surface, keys.id.clone(), zone)]
        };
        let row = |index| zone(Surface::Chain, Zone::Insert(index));
        let floating = WindowBounds {
            x: 0.,
            y: 0.,
            width: 526.,
            height: 300.,
        };
        let mixer = WindowId::Mixer;
        let toolbar = |from_right| {
            let bounds = lane.scroll.bounds();
            point(bounds.right() - px(from_right), bounds.top() - px(17.))
        };
        match self.stage {
            0 => {
                self.owner = keys.id.clone();
                self.revision = revision;
                self.instance = chain[9].instance_id.clone().unwrap();
                view.update(cx, |s, cx| {
                    s.document.windows.hidden = true;
                    s.workspace.mode = EditorMode::Mixer;
                    s.workspace.chain.open = false;
                    cx.notify();
                });
            }
            1 => {
                let strip = zone(Surface::Rack, Zone::Strip);
                self.at = strip.origin + point(px(75.), px(13.));
                pointer(window, self.at, Phase::Down(MouseButton::Left), cx);
                pointer(window, self.at, Phase::Up(MouseButton::Left), cx);
            }
            2 => {
                assert!(lane.open && state.selected_scope == self.owner, "FX count opens the strip's chain");
                assert!(lane.scroll.max_offset().x > px(2000.));
                window.dispatch_keystroke(Keystroke::parse("cmd-f").unwrap(), cx);
            }
            3 => {
                assert!(lane.focused(window, cx));
                for ch in "delay".chars() {
                    window.dispatch_keystroke(Keystroke {
                        modifiers: Modifiers::none(),
                        key: ch.to_string(),
                        key_char: Some(ch.to_string()),
                    }, cx);
                }
            }
            4 => {
                assert_eq!(lane.query, "delay");
                assert_eq!(lane.current, Some(1));
                assert!(!state.loop_enabled && !state.is_playing());
                window.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
            }
            5 => {
                assert!(!state.is_playing());
                assert_eq!(lane.current, Some(9), "query {:?} focus {}", lane.query, lane.focused(window, cx));
                self.offset = lane.scroll.offset().x;
                assert!(self.offset < px(-1500.));
                assert_eq!(revision, self.revision);
                right_click(window, row(9).center(), cx);
            }
            6 => {
                assert_eq!(lane.scroll.offset().x, self.offset);
                assert_eq!(state.document.mixer.insert.menu.as_ref().unwrap().index, Some(9));
                view.update(cx, |s, cx| s.insert_menu_action(Action::Bypass, window, cx));
            }
            7 => {
                assert_eq!(revision, self.revision + 1);
                assert_eq!(chain[9].bypass, Some(true));
                assert_eq!(lane.scroll.offset().x, self.offset);
                self.at = row(9).origin + point(px(32.), px(67.));
                pointer(window, self.at, Phase::Down(MouseButton::Left), cx);
            }
            8 => {
                assert!(state.document.plugin.gesture.is_some());
                self.at.y -= px(23.);
                pointer(window, self.at, Phase::Move, cx);
            }
            9 => pointer(window, self.at, Phase::Up(MouseButton::Left), cx),
            10 => {
                assert_eq!(revision, self.revision + 2);
                assert_eq!(chain[9].parameters.len(), 1);
                assert!(chain[1].parameters.is_empty() && chain[17].parameters.is_empty());
                let card = row(9);
                self.at = point(card.center().x, card.top() + px(14.));
                pointer(window, self.at, Phase::Down(MouseButton::Left), cx);
            }
            11 => {
                self.at.x = lane.scroll.bounds().right() - px(5.);
                pointer(window, self.at, Phase::Move, cx);
            }
            12 => {
                if lane.scroll.offset().x > self.offset - px(260.) { return; }
                self.at.x = lane.scroll.bounds().center().x;
                pointer(window, self.at, Phase::Move, cx);
            }
            13 => {
                self.destination = state.document.mixer.insert.drag.as_ref().unwrap().destination().unwrap();
                assert!(self.destination > 10);
                pointer(window, self.at, Phase::Up(MouseButton::Left), cx);
            }
            14 => {
                assert_eq!(revision, self.revision + 3);
                assert_eq!(lane.current, Some(self.destination));
                assert_eq!(chain[self.destination].instance_id.as_ref(), Some(&self.instance));
                assert_eq!(chain[self.destination].bypass, Some(true));
                view.update(cx, |s, _| s.document_request(DocumentOperation::Save));
            }
            15 => {
                if state.document.view.as_ref().unwrap().modified { return; }
                view.update(cx, |s, cx| {
                    s.select_mixer("mix_master");
                    cx.notify();
                });
            }
            16 => {
                assert!(lane.open && !lane.searching());
                assert_eq!(lane.scroll.offset().x, px(0.));
                view.update(cx, |s, cx| {
                    s.set_chain_open(false);
                    s.float_editor(EditorMode::Mixer);
                    s.document.windows.set_bounds(mixer, floating);
                    cx.notify();
                });
            }
            17 => {
                let strip = zone(Surface::Rack, Zone::Strip);
                click(window, strip.origin + point(px(75.), px(13.)), cx);
            }
            18 => {
                assert!(lane.open && state.document.windows.bounds(mixer).height > floating.height);
                click(window, toolbar(19.), cx);
            }
            19 => {
                assert!(!lane.open);
                assert_eq!(state.document.windows.state(mixer).bounds, floating);
                view.update(cx, |s, cx| {
                    s.open_chain(&self.owner, None);
                    cx.notify();
                });
            }
            20 => click(window, toolbar(308.), cx),
            21 => {
                assert!(lane.bypassed && lane.hits.len() == 6);
                click(window, toolbar(114.), cx);
            }
            22 => {
                assert_eq!(lane.layout.get(), crate::mixer::chain::layout::Layout::Compact);
                view.update(cx, |s, cx| {
                    s.document.windows.set_bounds(mixer, WindowBounds {width: 340., ..floating});
                    cx.notify();
                });
            }
            23 => {
                view.update(cx, |s, cx| {
                    s.set_chain_open(false);
                    assert_eq!(s.document.windows.state(mixer).bounds.width, 340.);
                    s.dock_editor(mixer, window, cx);
                    s.workspace.mode = EditorMode::Mixer;
                    s.document.windows.hidden = true;
                    s.open_chain(&self.owner, Some(8));
                    if s.theme.dark {
                        s.document.show_code = false;
                        s.workspace.inspector_open = true;
                        s.workspace.chain.preferred = None;
                    }
                    cx.notify();
                });
            }
            24 => {
                assert!(row(8).size.width > px(100.));
                assert_eq!(revision, self.revision + 3);
            }
            25 => eprintln!("Long chain smoke passed: FX entry, native search, bypass, device dial, edge scroll, instance order, save, owner change, floating panel, bypass navigation and compact mode"),
            _ => unreachable!(),
        }
        self.stage += 1;
    }
}

fn click(window: &mut Window, at: Point<Pixels>, cx: &mut App) {
    pointer(window, at, Phase::Down(MouseButton::Left), cx);
    pointer(window, at, Phase::Up(MouseButton::Left), cx);
}
