//! Drive the pinned buttons through the native event path on compact captures.
use crate::{
    app::preview::Preview, capture::plugins::builtin::pointer, plugin::panel::window::PluginWindow,
};
use gpui::*;

#[derive(Default)]
pub(super) struct Smoke {
    revision: Option<u64>,
    visited: usize,
    down: Option<Point<Pixels>>,
    max_scroll: f32,
}

impl Smoke {
    pub(super) fn step(
        &mut self,
        view: &Entity<Preview>,
        panel: &Entity<PluginWindow>,
        window: &Window,
        cx: &App,
    ) -> bool {
        let state = panel.read(cx);
        let Some(page) = state.sections() else {
            assert!(self.revision.is_none(), "section bar disappeared");
            super::readouts::measure(state, window);
            return true;
        };
        let groups = &page.groups;
        let revision = view.read(cx).document.view.as_ref().unwrap().revision;
        assert_eq!(*self.revision.get_or_insert(revision), revision);
        if let Some(at) = self.down.take() {
            pointer(window, at, 2, cx);
            self.visited += 1;
            return false;
        }
        let index = self.visited % groups.len();
        assert_eq!(state.section, index, "select {}", groups[index].title);
        assert_eq!(state.scroll.offset().y, px(0.));
        let bounds = state.parameter_bounds.borrow();
        let visible = page.groups[index]
            .controls
            .iter()
            .flat_map(|c| c.bindings())
            .filter_map(|id| bounds.get(&format!("plugin:{id}")))
            .any(|area| area.size.width > px(0.) && area.size.height > px(0.));
        assert!(visible, "missing controls for {}", groups[index].title);
        let group = &page.groups[index];
        if state.device == crate::plugin::appearance::Device::Wave && state.height >= 503. {
            let windows = &view.read(cx).document.windows;
            let id =
                crate::workspace::windows::manager::WindowId::Plugin(panel.entity_id().as_u64());
            let frame = windows.bounds(id);
            let bottom = windows.desktop.get().origin.y + px(frame.y + frame.height);
            for suffix in ["level", "unison"] {
                let dial = bounds[&format!("plugin:{}.{}", group.id, suffix)];
                assert!(
                    dial.bottom() <= bottom,
                    "{} {suffix} clipped: {dial:?} below {bottom:?}",
                    group.id
                );
            }
        }
        self.max_scroll = self.max_scroll.max(f32::from(state.scroll.max_offset().y));
        if self.visited == groups.len() {
            eprintln!(
                "Compact sections verified · {} groups · max scroll {} pt",
                groups.len(),
                self.max_scroll
            );
            return true;
        }
        super::readouts::measure(state, window);
        let next = (index + 1) % groups.len();
        let button = bounds[&format!("section-{next}")];
        assert!(button.size.width >= px(44.) && button.size.height >= px(20.));
        drop(bounds);
        self.down = Some(button.center());
        pointer(window, button.center(), 0, cx);
        false
    }
}
