//! One shared slot for the waveform and its bank chooser. Changing the choice
//! should not move the position strip or level controls under the pointer.
use super::window::PluginWindow;
use crate::plugin::appearance::Device;

pub(super) const TRIO_WIDTH: f32 = 940.;
const FULL_CANVAS: f32 = 224.;
// The tab bar, two selector rows, position, knobs, disclosure and module padding.
const FIXED_HEIGHT: f32 = 431.;
const CAPTIONS: f32 = 2. * 24. + 2.;
const PICKER_CHROME: f32 = 36. + 2. + 4. + 8. + 8.;

pub(crate) struct Oscillators {
    pub three_across: bool,
    pub inline_wave: bool,
    pub canvas: f32,
    pub tile: f32,
}

impl Oscillators {
    fn new(width: f32, height: f32) -> Self {
        // Compact panels show a single oscillator at a time. Reserve room for
        // the level and unison readouts there as well as in the full rack.
        let canvas = (height - FIXED_HEIGHT).clamp(110., FULL_CANVAS);
        let tile = ((canvas + CAPTIONS - PICKER_CHROME) / 3.).floor().min(58.);
        Self {
            three_across: width >= TRIO_WIDTH,
            // Keep both names readable with Triangle or the longest bank selected.
            inline_wave: width >= 1100.
                || (800.0..TRIO_WIDTH).contains(&width)
                || (376.0..720.).contains(&width),
            canvas,
            tile,
        }
    }

    pub fn display(&self) -> f32 {
        self.canvas + CAPTIONS
    }
}

impl PluginWindow {
    pub(crate) fn oscillators(&self) -> Oscillators {
        let height = if self.device == Device::Wave {
            self.height - self.keybed()
        } else {
            f32::INFINITY
        };
        Oscillators::new(self.width, height)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/panel/oscillators.rs"]
mod tests;
