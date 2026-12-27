//! Extras a bundled device shows only when its window has room: large dials and a keybed.
//! A short window drops them first, so diagrams and controls keep their usual size.
use super::window::PluginWindow;
use crate::{
    plugin::{
        appearance::Device,
        layout::model::{Control, Layout},
    },
    workspace::windows::internal_frame::{FRAME_HEIGHT, TITLE_HEIGHT},
};

/// Keys and their padding below the controls of an instrument.
pub(crate) const KEYBED: f32 = 50.;
/// Extra height of one row of large dials.
pub(crate) const HERO: f32 = 38.;
/// Diagrams can absorb this much before an extra has to go.
const SLACK: f32 = 48.;

fn plays_notes(device: Device) -> bool {
    matches!(
        device,
        Device::Wave | Device::Partials | Device::Noise | Device::Pads | Device::Sample
    )
}

/// A single row of up to five dials looks lost at the standard size.
pub(crate) fn few_dials(layout: &Layout) -> bool {
    let [page] = layout.pages.as_slice() else {
        return false;
    };
    let dials = |controls: &[Control]| {
        controls
            .iter()
            .filter(|c| !matches!(c, Control::Choice { .. }))
            .count()
    };
    page.groups.len() <= 2
        && (1..=5).contains(
            &page
                .groups
                .iter()
                .map(|g| dials(&g.controls))
                .sum::<usize>(),
        )
        && page
            .groups
            .iter()
            .flat_map(|g| &g.controls)
            .all(|c| !c.visual())
}

/// Height added to a bundled layout for its extras.
pub(crate) fn extras(layout: &Layout, device: Device) -> f32 {
    if device == Device::Monitor {
        return 0.;
    }
    let keys = if plays_notes(device) { KEYBED } else { 0. };
    keys + if few_dials(layout) { HERO } else { 0. }
}

impl PluginWindow {
    fn roomy(&self, layout: &Layout) -> bool {
        self.nameplate()
            && self.height + SLACK >= layout.size.height as f32 + TITLE_HEIGHT - FRAME_HEIGHT
    }

    /// Height reserved for the keybed of an instrument, or zero.
    pub(crate) fn keybed(&self) -> f32 {
        match &self.panel {
            Some(layout) if plays_notes(self.device) && self.roomy(layout) => KEYBED,
            _ => 0.,
        }
    }

    pub(crate) fn hero(&self) -> bool {
        self.device != Device::Monitor
            && self
                .panel
                .as_ref()
                .is_some_and(|layout| self.roomy(layout) && few_dials(layout))
    }

    /// Declared height without the extras this window leaves out.
    pub(super) fn preferred_height(&self, layout: &Layout) -> f32 {
        let height = layout.size.height as f32;
        if self.device == Device::External || self.roomy(layout) {
            height
        } else {
            height - extras(layout, self.device)
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/panel/sizing.rs"]
mod tests;
