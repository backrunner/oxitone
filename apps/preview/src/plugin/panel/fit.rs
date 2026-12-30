//! Space reserved for the workspace, source graphs and control rows. No scale transform:
//! short windows keep the same parameter labels, pointer targets and knob diameters.
use super::window::PluginWindow;
use crate::plugin::appearance::Device;
use crate::workspace::windows::internal_frame::{FRAME_HEIGHT, TITLE_HEIGHT};

// Three cards with four 76 pt controls each, card chrome and two gutters.
pub(crate) const WIDE: f32 = 1000.;
/// Nameplate and display bezels, added to the height of the controls themselves.
pub(crate) const CASE: f32 = 36.;
/// From here on a device shows its nameplate, enclosure and side-by-side modules.
pub(crate) const ROOMY: f32 = 720.;
const INSET: f32 = 12.;

pub(crate) fn initial_size(panel: (f32, f32), desktop: (f32, f32), device: Device) -> (f32, f32) {
    let (width, height) = desktop;
    let preferred = (panel.0, panel.1 + TITLE_HEIGHT);
    if width <= 300. || height <= 200. {
        return preferred;
    }
    let (max_w, max_h) = if device == Device::External {
        (width * 0.9, height * 0.92)
    } else {
        (width - INSET * 2., height - INSET * 2.)
    };
    (preferred.0.min(max_w), preferred.1.min(max_h))
}

/// A pinned row replaces groups that would otherwise continue on a second screen.
pub(super) fn pinned(plugin_id: &str, width: f32, height: f32) -> bool {
    if width < 720. {
        return true;
    }
    let height = height - CASE;
    match plugin_id {
        "oxitone.wavetable" => width < super::oscillators::TRIO_WIDTH,
        "oxitone.eq" => width < WIDE && height < 740.,
        "oxitone.isolator" => height < 700.,
        "oxitone.dynamic-eq" | "oxitone.multiband-transient" => width < WIDE || height < 710.,
        "oxitone.noise" | "oxitone.additive" | "oxitone.drumkit" => width < WIDE || height < 650.,
        _ => false,
    }
}

/// Spread leftover knobs across equally sized rows. Six dials use two rows
/// of three instead of five and a single oversized control.
pub(super) fn columns(content_width: f32, dials: u32, narrow: bool) -> u32 {
    let cell = if narrow { 75. } else { 82. };
    let slots = (content_width / cell).floor().max(1.) as u32;
    if dials > slots {
        dials.div_ceil(dials.div_ceil(slots))
    } else {
        slots
    }
}

pub(super) fn dial_count(
    group: &crate::plugin::layout::model::Group,
    width: f32,
    across: usize,
    synth: bool,
    pinned: bool,
) -> u32 {
    use crate::plugin::layout::model::Control;
    if synth && group.id == "depths" && width >= 332. {
        return 5;
    }
    if pinned && !synth {
        let dials = group
            .controls
            .iter()
            .filter(|c| matches!(c, Control::Knob { .. } | Control::Toggle { .. }))
            .count() as u32;
        return columns(width - 18., dials, width < ROOMY);
    }
    let cell = match across {
        4 => 72.,
        3 => 76.,
        _ => 82.,
    };
    group
        .columns
        .min(((width - 18.) / cell).floor().max(1.) as u32)
}

fn shrink(preferred: f32, height: f32, full: f32, minimum: f32) -> f32 {
    let ideal = preferred + TITLE_HEIGHT - FRAME_HEIGHT;
    let missing = (ideal - height).max(0.);
    (full - missing).max(minimum)
}

impl PluginWindow {
    /// Trim vertical whitespace only when the workspace actually restricts the panel.
    pub(super) fn tight_rows(&self) -> bool {
        self.device != Device::External
            && self.height < 610.
            && self.panel.as_ref().is_some_and(|layout| {
                self.height < self.preferred_height(layout) + TITLE_HEIGHT - FRAME_HEIGHT
            })
    }

    pub(crate) fn small_panel(&self) -> bool {
        self.width < 720. && self.tight_rows()
    }

    /// Allocate the available space to the drawing before the scroll container lays out.
    /// The result never depends on last frame's scroll range or the selected parameter.
    pub(crate) fn plot_height(&self, full: f32, minimum: f32) -> f32 {
        let Some(layout) = &self.panel else {
            return full;
        };
        if self.device == Device::External {
            return full;
        }
        if self.visible_section().is_some() && self.width >= 720. {
            if self.device == Device::Tape {
                // The two response charts share one column alongside the reels.
                // Allow for both headings, display insets and the speed selector.
                return ((self.height - 348.) * 0.5).clamp(minimum, full);
            }
            // The selected group has one dial row, possibly a choice and sample picker.
            let fixed = if self.device == Device::Pads {
                422.
            } else {
                390.
            };
            return (self.height - fixed - CASE - self.keybed()).clamp(minimum, full);
        }
        // Narrow meters also have a pinned control row. Keep about 150 pt of
        // signal after allowing for the horizontal and vertical axis labels.
        let minimum =
            if self.device == Device::Monitor && self.small_panel() && self.sections().is_some() {
                minimum.min(188.)
            } else {
                minimum
            };
        shrink(self.preferred_height(layout), self.height, full, minimum)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/panel/fit.rs"]
mod tests;
