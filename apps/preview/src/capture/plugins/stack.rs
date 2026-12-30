//! A fully hidden device keeps its instance and scroll position, then
//! immediately resumes rendering and keyboard input as it is exposed.
use crate::{
    app::preview::Preview,
    plugin::{details::DetailTarget, panel::window::PluginWindow},
    workspace::windows::manager::WindowId,
};
use gpui::*;

pub(super) fn cover(view: &Entity<Preview>, panel: &Entity<PluginWindow>, cx: &mut App) {
    panel.read(cx).parameter_bounds.borrow_mut().clear();
    view.update(cx, |s, cx| {
        let project = s.project.as_ref().unwrap();
        let id = project.snapshot.channels[0].id.clone();
        let synth = s.open_plugin(DetailTarget::Instrument(id), cx).unwrap();
        s.document
            .windows
            .toggle_maximize(WindowId::Plugin(synth.entity_id().as_u64()));
        cx.notify();
    });
}

pub(super) fn reveal(view: &Entity<Preview>, panel: &Entity<PluginWindow>, cx: &mut App) {
    let id = WindowId::Plugin(panel.entity_id().as_u64());
    assert!(panel.read(cx).parameter_bounds.borrow().is_empty());
    view.update(cx, |s, cx| {
        let windows = &mut s.document.windows;
        assert_eq!(s.plugin_windows.len(), 2);
        assert!(windows.visible.contains(&id));
        let top = windows.front().unwrap();
        assert_ne!(top, id);
        assert!(windows.state(top).maximized);
        windows.toggle_maximize(top);
        let mut bounds = windows.bounds(top);
        bounds.x = windows.bounds(id).x + 72.;
        bounds.width = 410.;
        bounds.height = 540.;
        windows.set_bounds(top, bounds);
        cx.notify();
    });
}

pub(super) fn close_cover(view: &Entity<Preview>, w: &mut Window, cx: &mut App) {
    view.update(cx, |s, cx| {
        let top = s.document.windows.front().unwrap();
        s.close_internal(top, w, cx);
        assert_eq!(s.plugin_windows.len(), 1);
        cx.notify();
    });
}
