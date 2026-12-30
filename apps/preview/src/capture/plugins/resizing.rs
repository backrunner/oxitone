//! Exercise actual panel breakpoints without changing the display or rebuilding
//! the project. Short windows may scroll vertically, but no control may escape sideways.
use crate::{
    app::preview::Preview,
    plugin::panel::window::PluginWindow,
    workspace::windows::{
        internal_frame::FRAME_HEIGHT,
        manager::{WindowBounds, WindowId},
    },
};
use gpui::*;

const FRAMES: [(f32, f32); 14] = [
    (340., 180.),
    (340., 480.),
    (378., 512.),
    (410., 540.),
    (560., 540.),
    (719., 560.),
    (722., 605.),
    (802., 600.),
    (880., 640.),
    (942., 590.),
    (960., 635.),
    (1002., 720.),
    (1102., 675.),
    (1160., 772.),
];

#[derive(Default)]
pub(super) struct Smoke {
    start: Option<(WindowBounds, String, u64)>,
    frame: usize,
    page: usize,
    samples: usize,
    done: bool,
}

impl Smoke {
    pub(super) fn step(
        &mut self,
        view: &Entity<Preview>,
        panel: &Entity<PluginWindow>,
        window: &Window,
        cx: &mut App,
    ) -> bool {
        if self.done {
            return true;
        }
        let state = panel.read(cx);
        let windows = &view.read(cx).document.windows;
        let id = WindowId::Plugin(panel.entity_id().as_u64());
        let frame = windows.bounds(id);
        let revision = view.read(cx).document.view.as_ref().unwrap().revision;
        let layout = state.panel.as_ref().unwrap();
        if let Some((_, _, original)) = &self.start {
            assert_eq!(revision, *original);
            let (width, height) = FRAMES[self.frame];
            assert!((state.width + 2. - width).abs() <= 1.);
            assert!((state.height + FRAME_HEIGHT - height).abs() <= 1.);
            eprintln!(
                "Resize case · {} · {}x{} · {} · group {} · scroll {}",
                layout.plugin_id,
                frame.width,
                frame.height,
                state.page,
                state.section,
                f32::from(state.scroll.max_offset().y)
            );
            // At the three shortest sizes vertical scrolling preserves targets.
            // The rest of this fixture matrix fits on one screen per group.
            if height >= 540. && state.scroll.max_offset().y > px(0.) {
                eprintln!("Control outside frame · unexpected vertical scroll");
            }
            super::readouts::measure(state, window);
            super::readouts::graph_values(state);
            let left = windows.desktop.get().origin.x + px(frame.x) - px(1.);
            let right = left + px(frame.width + 2.);
            for (key, area) in state.parameter_bounds.borrow().iter() {
                if key.starts_with("plugin:")
                    || key.starts_with("section-")
                    || key.starts_with("page:")
                    || key.starts_with("host:")
                {
                    if area.left() < left || area.right() > right {
                        eprintln!(
                            "Control outside frame · {key} · {area:?} · {left:?} to {right:?}"
                        );
                    }
                }
            }
            self.samples += 1;
            if state
                .sections()
                .is_some_and(|p| state.section + 1 < p.groups.len())
            {
                panel.update(cx, |p, cx| {
                    p.section += 1;
                    p.scroll.set_offset(Default::default());
                    cx.notify();
                });
                return false;
            }
            self.page += 1;
            if self.page == layout.pages.len() {
                self.page = 0;
                self.frame += 1;
            }
        } else {
            self.start = Some((frame, state.page.clone(), revision));
        }
        let (mut bounds, original, _) = self.start.as_ref().unwrap().clone();
        let page = match FRAMES.get(self.frame) {
            Some(&(width, height)) => {
                bounds.width = width;
                bounds.height = height;
                layout.pages[self.page].id.clone()
            }
            None => {
                self.done = true;
                eprintln!(
                    "Resize checked · {} states · {} sizes",
                    self.samples,
                    FRAMES.len()
                );
                original
            }
        };
        panel.update(cx, |state, cx| {
            // Select a multi-axis handle without moving it. The pointer smoke
            // exercises actual selection. Resize covers the intermediate widths.
            state.graph_selected = if self.done {
                None
            } else {
                state.plots.first().and_then(|plot| {
                    plot.handles
                        .iter()
                        .max_by_key(|h| {
                            [&h.x, &h.y, &h.auxiliary]
                                .iter()
                                .filter(|axis| axis.is_some())
                                .count()
                        })
                        .map(|h| h.key())
                })
            };
            state.page = page;
            state.section = 0;
            state.scroll.set_offset(Default::default());
            cx.notify();
        });
        view.update(cx, |s, cx| {
            s.document.windows.set_bounds(id, bounds);
            cx.notify();
        });
        false
    }
}
