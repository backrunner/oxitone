//! Workspace state for the selected strip's device lane. Search moves the viewport
//! without hiding or renumbering devices, preserving unambiguous drag destinations.
use super::layout::Layout;
use crate::workspace::windows::manager::{WindowBounds, WindowId};
use crate::{app::preview::Preview, mixer::model::EffectSlot};
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};
use std::cell::Cell;

#[derive(Default)]
pub struct Chain {
    pub open: bool,
    pub preferred: Option<Layout>,
    attachment: Option<(WindowBounds, WindowBounds)>,
    pub layout: Cell<Layout>,
    pub scroll: ScrollHandle,
    pub input: Option<Entity<InputState>>,
    subscription: Option<Subscription>,
    pub bypassed: bool,
    pub query: String,
    pub current: Option<usize>,
    pub hits: Vec<usize>,
    pub reveal: Cell<Option<usize>>,
}

impl Chain {
    pub fn reset_owner(&mut self) {
        self.input = None;
        self.subscription = None;
        self.bypassed = false;
        self.query.clear();
        self.current = None;
        self.hits.clear();
        self.reveal.set(None);
        self.scroll.set_offset(point(px(0.), px(0.)));
    }

    pub fn focused(&self, window: &Window, cx: &App) -> bool {
        self.open
            && self
                .input
                .as_ref()
                .is_some_and(|input| input.read(cx).focus_handle(cx).contains_focused(window, cx))
    }

    pub fn searching(&self) -> bool {
        !self.query.is_empty() || self.bypassed
    }

    fn matches(&self, effects: &[EffectSlot]) -> Vec<usize> {
        if !self.searching() {
            return Vec::new();
        }
        let number = self.query.trim_start_matches('#').parse::<usize>().ok();
        effects
            .iter()
            .enumerate()
            .filter_map(|(i, effect)| {
                let matches = self.query.is_empty()
                    || number == Some(i + 1)
                    || effect.name.to_lowercase().contains(&self.query);
                (matches && (!self.bypassed || effect.bypass)).then_some(i)
            })
            .collect()
    }

    fn reconcile(&mut self, old: &[EffectSlot], new: &[EffectSlot]) {
        if !self.searching() {
            if self.open
                && new.len() == old.len() + 1
                && old.iter().zip(new).all(|(a, b)| a.instance == b.instance)
            {
                self.reveal.set(Some(old.len()));
            }
            return;
        }
        self.hits = self.matches(new);
        let instance = self.current.and_then(|i| old.get(i)?.instance.as_ref());
        let matched = instance.and_then(|id| {
            self.hits
                .iter()
                .copied()
                .find(|&i| new[i].instance.as_ref() == Some(id))
        });
        let current = matched.or_else(|| self.hits.first().copied());
        if current != self.current {
            self.current = current;
            self.reveal.set(current);
        }
    }
}

impl Preview {
    pub fn reconcile_chain(&mut self, project: &crate::engine::model::ViewProject) {
        let chain = &mut self.workspace.chain;
        if !chain.open && !chain.searching() {
            return;
        }
        let selected = |s: &&crate::mixer::model::Strip| s.id == self.selected_scope;
        let old = self
            .project
            .as_ref()
            .and_then(|p| crate::mixer::model::strips(p).iter().find(selected));
        let new = crate::mixer::model::strips(project).iter().find(selected);
        if let (Some(old), Some(new)) = (old, new) {
            chain.reconcile(&old.effects, &new.effects);
        }
    }

    pub fn open_chain(&mut self, owner: &str, index: Option<usize>) {
        self.select_mixer(owner);
        self.set_chain_open(true);
        let chain = &mut self.workspace.chain;
        if let Some(i) = index {
            chain.reset_owner();
            chain.reveal.set(Some(i));
        }
    }

    /// A floating Mixer can grow into unused desktop space. Restore the old rectangle
    /// on close only if the user has not moved or resized the larger window.
    pub fn set_chain_open(&mut self, open: bool) {
        let chain = &mut self.workspace.chain;
        if chain.open == open {
            return;
        }
        chain.open = open;
        let windows = &mut self.document.windows;
        let id = WindowId::Mixer;
        let state = windows.state(id);
        if !open {
            if let Some((old, attached)) = chain.attachment.take() {
                if state.bounds == attached {
                    windows.set_bounds(id, old);
                }
            }
        } else if windows.mixer_open && !state.maximized {
            let old = state.bounds;
            let mut attached = old;
            // Allow room for the minimum strip, toolbar, scrollbars and window frame.
            let target = 356. + 54. + 37. + Layout::Devices.height();
            attached.height = target.min(f32::from(windows.desktop.get().size.height));
            if attached.height > old.height {
                let attached = attached.fit(windows.desktop.get().size);
                windows.set_bounds(id, attached);
                chain.attachment = Some((old, attached));
            }
        }
    }

    pub fn prepare_chain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chain = &mut self.workspace.chain;
        if !chain.open || chain.input.is_some() {
            return;
        }
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Find FX")
                .clean_on_escape()
        });
        chain.subscription =
            Some(
                cx.subscribe_in(&input, window, |this, input, e: &InputEvent, _, cx| {
                    match e {
                        InputEvent::Change => {
                            let query = input.read(cx).value().trim().to_lowercase();
                            if query == this.workspace.chain.query {
                                return;
                            }
                            this.workspace.chain.query = query;
                            this.navigate_chain(0);
                        }
                        InputEvent::PressEnter { shift, .. } => {
                            this.navigate_chain(if *shift { -1 } else { 1 })
                        }
                        _ => return,
                    }
                    cx.notify();
                }),
            );
        chain.input = Some(input);
    }

    /// Zero restarts a search. Arrows step by device when no query is active.
    pub fn navigate_chain(&mut self, step: i32) {
        let Some(strip) = self.project.as_ref().and_then(|p| {
            crate::mixer::model::strips(p)
                .iter()
                .find(|s| s.id == self.selected_scope)
        }) else {
            return;
        };
        let chain = &mut self.workspace.chain;
        if step == 0 {
            chain.hits = chain.matches(&strip.effects);
        }
        if !chain.searching() {
            chain.current = None;
            if step != 0 {
                scroll(&chain.scroll, step as f32 * chain.layout.get().stride());
            }
            return;
        }
        chain.current = next(&chain.hits, chain.current, step);
        chain.reveal.set(chain.current);
    }
}

pub fn scroll(handle: &ScrollHandle, amount: f32) {
    let x = (handle.offset().x - px(amount)).clamp(-handle.max_offset().x, px(0.));
    handle.set_offset(point(x, px(0.)));
}

fn next(hits: &[usize], current: Option<usize>, step: i32) -> Option<usize> {
    let pos = current.and_then(|i| hits.binary_search(&i).ok());
    match (pos, step) {
        (Some(i), 1) => Some(hits[(i + 1) % hits.len()]),
        (Some(i), -1) => Some(hits[(i + hits.len() - 1) % hits.len()]),
        (_, -1) => hits.last().copied(),
        _ => hits.first().copied(),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/mixer/chain/state.rs"]
mod tests;
