//! Real pointer drag from Library rows onto the mixer: drop on a strip appends an effect,
//! drop on a Chain insert replaces only that instance. One release = one revision.
use super::Phase::{Down, Move, Up};
use crate::{
    app::preview::Preview,
    mixer::inserts::insert::{Surface, Zone},
    mixer::plugin_drop::PluginDrop,
    workspace::windows::manager::{WindowBounds, WindowId},
};
use gpui::*;

#[derive(Default)]
pub struct Smoke {
    stage: u8,
    revision: u64,
    at: Point<Pixels>,
    before: Vec<(String, String)>,
    plugins: Vec<(String, String)>,
}
impl Smoke {
    /// Returns true once both drops are accepted and the Library is closed again.
    pub fn step(
        &mut self,
        owner: &str,
        view: &Entity<Preview>,
        window: &Window,
        cx: &mut App,
    ) -> bool {
        let chain = |cx: &App| -> Vec<(String, String)> {
            view.read(cx).project.as_ref().unwrap().snapshot.channels[0]
                .effect_chain
                .iter()
                .map(|e| (e.instance_id.clone().unwrap(), e.plugin_id.clone()))
                .collect()
        };
        let zone = |surface: Surface, zone: Zone, cx: &App| {
            view.read(cx).document.mixer.insert.bounds.borrow()[&(surface, owner.to_owned(), zone)]
        };
        let row = |handle: &str, cx: &App| view.read(cx).document.manager.rows.borrow()[handle];
        let drop = |cx: &App| {
            let s = view.read(cx);
            s.document
                .mixer
                .insert
                .library
                .as_ref()
                .and_then(|d| d.drop.clone())
        };
        let revision = view.read(cx).document.view.as_ref().unwrap().revision;
        match self.stage {
            0 => {
                self.revision = revision;
                self.before = chain(cx);
                view.update(cx, |s, cx| {
                    let state = &mut s.document.manager;
                    (state.open, state.searching, state.category) = (true, false, 2);
                    state.assignment = None;
                    state.query.clear();
                    s.document.windows.hidden = false;
                    s.document.windows.set_bounds(
                        WindowId::Plugins,
                        WindowBounds {
                            x: 300.,
                            y: 150.,
                            width: 340.,
                            height: 380.,
                        },
                    );
                    s.document.windows.focus(WindowId::Plugins);
                    cx.notify();
                });
            }
            1 => {
                self.plugins = view
                    .read(cx)
                    .library_entries()
                    .into_iter()
                    .filter(|e| e.kind == "effect" && e.availability == "available")
                    .take(2)
                    .map(|e| (e.handle.clone(), e.plugin_id.clone()))
                    .collect();
                assert_eq!(self.plugins.len(), 2, "two built-in effects in the Library");
                self.at = row(&self.plugins[0].0, cx).center();
                super::pointer(window, self.at, Down(MouseButton::Left), cx);
            }
            2 | 5 => {
                let handle = &self.plugins[usize::from(self.stage == 5)].0;
                let s = view.read(cx);
                assert_eq!(s.document.manager.selected.as_ref(), Some(handle));
                assert!(
                    s.document.mixer.insert.library.is_some(),
                    "row press arms a drag"
                );
                self.at = if self.stage == 2 {
                    zone(Surface::Rack, Zone::Strip, cx).origin + point(px(46.), px(24.))
                } else {
                    zone(Surface::Chain, Zone::Insert(0), cx).center()
                };
                super::pointer(window, self.at, Move, cx);
            }
            3 | 6 => {
                let expected = if self.stage == 3 {
                    (Surface::Rack, None)
                } else {
                    (Surface::Chain, Some(0))
                };
                assert_eq!(
                    drop(cx),
                    Some(PluginDrop {
                        surface: expected.0,
                        owner: owner.to_owned(),
                        slot: expected.1,
                    }),
                    "strip space appends; an insert under the pointer is replaced"
                );
                super::pointer(window, self.at, Up(MouseButton::Left), cx);
            }
            4 => {
                assert_eq!(
                    revision,
                    self.revision + 1,
                    "one drop = one source revision"
                );
                let after = chain(cx);
                assert_eq!(after[..self.before.len()], self.before[..]);
                assert_eq!(after.last().unwrap().1, self.plugins[0].1);
                self.before = after;
                self.at = row(&self.plugins[1].0, cx).center();
                super::pointer(window, self.at, Down(MouseButton::Left), cx);
            }
            7 => {
                assert_eq!(revision, self.revision + 2);
                let after = chain(cx);
                assert_eq!(
                    after.len(),
                    self.before.len(),
                    "replace keeps the chain length"
                );
                assert_eq!(after[0].1, self.plugins[1].1);
                assert_ne!(
                    after[0].0, self.before[0].0,
                    "replacement is a new instance"
                );
                assert_eq!(after[1..], self.before[1..], "other inserts keep identity");
                view.update(cx, |s, cx| {
                    s.document.manager.open = false;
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
