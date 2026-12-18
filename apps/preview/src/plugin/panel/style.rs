//! A shared palette for an instrument or insert, resolved with the panel itself.
use super::window::{DetailTab, PluginWindow};
use crate::{
    engine::model::ViewProject,
    plugin::{appearance::Device, details::PluginDetails},
    ui::theme::{mix, Theme},
};

impl PluginWindow {
    pub(super) fn resolve_device(project: &ViewProject, details: Option<&PluginDetails>) -> Device {
        let Some(details) = details else {
            return Device::External;
        };
        let plugin = &details.info.descriptor;
        let bundled = details.info.library.is_none()
            && !project
                .panels
                .layouts
                .contains_key(&(plugin.plugin_id.clone(), plugin.plugin_version.clone()));
        Device::for_plugin(&plugin.plugin_id, &plugin.plugin_version, bundled)
    }

    pub(crate) fn panel_theme(&self) -> Theme {
        let mut theme = self.theme;
        if self.device != Device::External {
            let accent = self.device.tint(theme);
            theme.tracks.swap(0, self.device.palette_index());
            theme.tracks[0] = accent;
            theme.accent = accent;
            theme.on_accent = theme.on_color(accent);
            theme.selected = mix(theme.panel, accent, if theme.dark { 0.17 } else { 0.13 });
        }
        theme
    }

    pub(crate) fn single_page(&self) -> bool {
        self.device != Device::External
            && self.tab == DetailTab::Panel
            && self
                .panel
                .as_ref()
                .is_some_and(|layout| layout.pages.len() == 1)
    }

    /// The title bar already names the insert. Keep its actions and host controls together.
    pub(crate) fn compact_insert(&self) -> bool {
        self.width < 600.
            && self.single_page()
            && self
                .details
                .as_ref()
                .is_some_and(|d| d.parameters.iter().any(|p| p.host && p.spec.id == "bypass"))
    }

    pub(crate) fn oscillator_theme(&self, id: &str) -> Theme {
        let mut theme = self.panel_theme();
        if self.device == Device::Wave {
            match id.split('.').next() {
                Some("oscB") => std::mem::swap(&mut theme.accent, &mut theme.secondary),
                Some("oscC") => {
                    theme.secondary = theme.accent;
                    theme.accent = theme.track(1);
                }
                _ => {}
            }
            theme.on_accent = theme.on_color(theme.accent);
        }
        theme
    }
}
