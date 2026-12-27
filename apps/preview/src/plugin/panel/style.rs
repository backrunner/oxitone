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
        self.identity().map_or(self.theme, |identity| {
            self.keyed(palette::faceplate(self.theme, identity))
        })
    }

    /// Colors behind display glass: traces, axes and handles.
    pub(crate) fn screen_theme(&self) -> Theme {
        self.identity()
            .map_or(self.theme, |identity| self.keyed(palette::screen(identity)))
    }

    /// Trace zero always belongs to the device; its family color moves out of the way.
    fn keyed(&self, mut theme: Theme) -> Theme {
        theme.tracks.swap(0, self.device.palette_index());
        theme.tracks[0] = theme.accent;
        theme
    }

    /// Side cheeks of the enclosure reduce the width available to its content.
    pub(crate) fn cheeks(&self) -> f32 {
        if self.width < super::fit::ROOMY {
            return 0.;
        }
        let cheek = self.identity().map_or(0., |i| i.finish.cheeks());
        // On a laptop the enclosure gives way before three displays lose their shared row.
        let spare = (self.width - super::fit::WIDE) / 2.;
        if spare >= 0. {
            cheek.min(spare.floor())
        } else {
            cheek
        }
    }

    /// The nameplate needs a full-width window that is not short of height.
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
