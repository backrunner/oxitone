//! Open a reusable plugin view inside the workspace; no native window or DSP creation.
use crate::{
    app::preview::Preview,
    plugin::details::{self, DetailTarget},
    plugin::panel::window::PluginWindow,
    workspace::windows::manager::WindowId,
};
use gpui::*;
impl Preview {
    pub fn open_plugin(
        &mut self,
        target: DetailTarget,
        cx: &mut Context<Self>,
    ) -> Option<Entity<PluginWindow>> {
        let project = self.project.clone()?;
        let key = crate::plugin::identity::key(&project, &target);
        if let Some(entity) = self.plugin_windows.get(&key).cloned() {
            self.document
                .windows
                .focus(WindowId::Plugin(entity.entity_id().as_u64()));
            entity.update(cx, |view, cx| {
                view.request_focus = true;
                cx.notify();
            });
            cx.notify();
            return Some(entity);
        }
        let details = details::resolve(&project, &target)?;
        let owner = cx.entity();
        let status = crate::plugin::panel::resolve::sync_status(self);
        let theme = self.theme;
        let entity = cx.new(|cx| PluginWindow::new(details, project, owner, status, theme, cx));
        entity.update(cx, |panel, _| {
            panel.recording = self
                .document
                .view
                .as_ref()
                .and_then(|v| v.vst3_recording.clone());
        });
        let id = WindowId::Plugin(entity.entity_id().as_u64());
        if let Some(panel) = &entity.read(cx).panel {
            let mut bounds = self.document.windows.state(id).bounds;
            let desktop = self.document.windows.desktop.get().size;
            (bounds.width, bounds.height) = crate::plugin::panel::fit::initial_size(
                (panel.size.width as f32, panel.size.height as f32),
                (f32::from(desktop.width), f32::from(desktop.height)),
                entity.read(cx).device,
            );
            if desktop.width > px(300.) && desktop.height > px(200.) {
                let offset = (self.plugin_windows.len() % 5) as f32 * 18.;
                bounds.x = ((f32::from(desktop.width) - bounds.width) * 0.5 + offset).round();
                bounds.y = ((f32::from(desktop.height) - bounds.height) * 0.42 + offset).round();
                bounds = bounds.fit(desktop);
            }
            self.document.windows.set_bounds(id, bounds);
        }
        self.document.windows.focus(id);
        self.plugin_windows.insert(key, entity.clone());
        cx.notify();
        Some(entity)
    }
}
