//! Exercise a real sample assignment via the key map and the browser resource targets.
use super::builtin::pointer;
use crate::{
    app::preview::Preview,
    document::wire::DocumentOperation,
    plugin::{appearance::Device, panel::window::PluginWindow, sample_map::BankPage},
};
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    stage: u8,
    visited: usize,
    revision: u64,
    original: Vec<(String, String)>,
    down: Option<Point<Pixels>>,
}

impl Smoke {
    pub(super) fn step(
        &mut self,
        view: &Entity<Preview>,
        panel: &Entity<PluginWindow>,
        window: &Window,
        cx: &mut App,
    ) -> bool {
        if let Some(at) = self.down.take() {
            pointer(window, at, 2, cx);
            return false;
        }
        if self.stage == 9 {
            return true;
        }
        let p = panel.read(cx);
        let bank = p.sample_bank().unwrap();
        let drum = p.device == Device::Pads;
        let index = if drum { 0 } else { 23 };
        let key = &bank.slots[index].key;
        let document = view.read(cx).document.view.as_ref().unwrap();
        let revision = document.revision;
        let bound = &p.details.as_ref().unwrap().resources;
        if self.visited == 0 {
            assert_eq!(bank.slots.len(), 24);
            assert_eq!(bank.slots[0].uses, if drum { 2 } else { 1 });
            self.original = bound.clone();
            self.revision = revision;
        }
        if self.stage <= 4 {
            assert_eq!(revision, self.revision);
        }
        let button = |id: &str| p.parameter_bounds.borrow()[id].center();
        let zone = |i: usize| {
            let chart = p.parameter_bounds.borrow()["mapping-area"];
            let [x, y, w, h] = p.plots[0].regions[i].rect;
            chart.origin
                + point(
                    chart.size.width * (x + w * 0.5),
                    chart.size.height * (y + h * 0.5),
                )
        };
        let mut click = None;
        let mut request = None;
        let stage = self.stage;
        match stage {
            0 => {
                let page = BankPage::new(p.width, bank.slots.len(), p.sample_anchor);
                assert_eq!(page.number, self.visited);
                assert_eq!(p.scroll.max_offset().y, px(0.));
                let entries = p.sample_slots.borrow();
                assert_eq!(entries.len(), page.end - page.start);
                for (offset, slot) in bank.slots[page.start..page.end].iter().enumerate() {
                    let n = page.start + offset;
                    let prefix = if drum { "pad" } else { "region" };
                    assert_eq!(slot.key, format!("{prefix}_{n}"));
                    let area = entries[&slot.key];
                    assert!(area.size.width >= px(110.) && area.size.height >= px(20.));
                }
                self.visited += 1;
                if self.visited == page.pages {
                    self.stage = 1;
                }
                click = Some(button("samples-next"));
            }
            1 => {
                assert_eq!(p.sample_anchor, 0);
                click = Some(zone(23));
            }
            2 => {
                assert_eq!(p.sample_anchor, 23);
                let last = &bank.slots[23].key;
                assert_eq!(p.resource_picker.as_ref(), Some(last));
                click = Some(p.sample_slots.borrow()[last].center());
            }
            3 => {
                assert!(p.resource_picker.is_none());
                click = Some(zone(bank.assignment.len() - 1));
            }
            4 => {
                assert_eq!(p.resource_picker.as_ref(), Some(key));
                assert!(p.sample_slots.borrow().contains_key(key));
                click = Some(button("first-sample"));
            }
            5..=8 => {
                let mut expected = self.original.clone();
                if self.stage != 6 {
                    let id = &document.arrangement_order.as_ref().unwrap().samples[0];
                    let selected = expected.iter_mut().find(|(k, _)| k == key).unwrap();
                    assert_ne!(selected.1, *id);
                    selected.1.clone_from(id);
                }
                assert_eq!(bound, &expected);
                match self.stage {
                    5 => {
                        assert_eq!(revision, self.revision + 1);
                        request = Some(DocumentOperation::Undo);
                    }
                    6 => request = Some(DocumentOperation::Redo),
                    7 => request = Some(DocumentOperation::Save),
                    _ => {
                        assert!(!document.modified);
                        if index != 0 {
                            click = Some(button("samples-next"));
                        }
                        eprintln!("Sample bank verified · 24 slots · {} pages · map selection, Undo, Redo, Save", self.visited);
                    }
                }
            }
            _ => unreachable!(),
        }
        if stage != 0 {
            self.stage += 1;
        }
        if let Some(at) = click {
            self.down = Some(at);
            pointer(window, at, 0, cx);
        }
        if let Some(operation) = request {
            view.update(cx, |owner, cx| {
                owner.document_request(operation);
                cx.notify();
            });
        }
        false
    }
}
