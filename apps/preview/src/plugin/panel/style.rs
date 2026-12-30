//! A shared palette for an instrument or insert, resolved with the panel itself.
use super::window::{DetailTab, PluginWindow};
use crate::{
    engine::model::ViewProject,
    plugin::{
        appearance::Device,
        details::PluginDetails,
        skin::{
            identity::{self as skin, Identity},
            palette,
        },
    },
    ui::theme::Theme,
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

    /// Bundled devices carry a product identity. Authored and external panels keep the host look.
    pub(crate) fn identity(&self) -> Option<Identity> {
        if self.device == Device::External {
            return None;
        }
        skin::identity(&self.details.as_ref()?.info.descriptor.plugin_id)
    }

    /// Colors of the faceplate: navigation, captions, dials and selectors.
    pub(crate) fn panel_theme(&self) -> Theme {
        *self.faceplate.get_or_init(|| {
            self.identity().map_or(self.theme, |identity| {
                self.keyed(palette::faceplate(self.theme, identity))
            })
        })
    }

    /// Colors behind display glass: traces, axes and handles.
    pub(crate) fn screen_theme(&self) -> Theme {
        *self.glass.get_or_init(|| {
            self.identity()
                .map_or(self.theme, |identity| self.keyed(palette::screen(identity)))
        })
    }

    pub(super) fn invalidate_colors(&mut self) {
        self.faceplate.take();
        self.glass.take();
    }

    /// Trace zero always belongs to the device; its family color moves out of the way.
    fn keyed(&self, mut theme: Theme) -> Theme {
        theme.tracks.swap(0, self.device.palette_index());
        theme.tracks[0] = theme.accent;
        theme
    }

    /// Narrow devices move the mark and name into their window title.
    pub(crate) fn nameplate(&self) -> bool {
        self.identity().is_some() && self.width >= super::fit::ROOMY
    }

    pub(crate) fn single_page(&self) -> bool {
        self.device != Device::External
            && self.tab == DetailTab::Panel
            && self
                .panel
                .as_ref()
                .is_some_and(|layout| layout.pages.len() == 1)
    }

    pub(crate) fn inline_host(&self) -> bool {
        self.single_page() || (self.width >= 600. && self.authored_title().is_some())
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
        self.oscillator_colors(self.panel_theme(), id)
    }

    pub(crate) fn oscillator_screen(&self, id: &str) -> Theme {
        self.oscillator_colors(self.screen_theme(), id)
    }

    fn oscillator_colors(&self, mut theme: Theme, id: &str) -> Theme {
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
