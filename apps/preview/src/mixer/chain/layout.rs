//! Geometry shared by horizontal scrolling, device culling and reorder hit testing.
use std::ops::Range;

pub const GAP: f32 = 12.;
pub const EDGE: f32 = 8.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    Devices,
    Compact,
}

impl Layout {
    pub const MIN_FULL_HEIGHT: f32 = 270.;

    pub fn for_mixer(height: f32, preferred: Option<Self>) -> Self {
        // Always leave room for the strip header and its FX button.
        if height < Self::MIN_FULL_HEIGHT {
            return Self::Compact;
        }
        preferred.unwrap_or(if height < 390. {
            Self::Compact
        } else {
            Self::Devices
        })
    }

    pub fn height(self) -> f32 {
        match self {
            Self::Devices => 158.,
            Self::Compact => 118.,
        }
    }

    pub fn stride(self) -> f32 {
        match self {
            Self::Devices => 204.,
            Self::Compact => 148.,
        }
    }

    pub fn left(self, device: usize) -> f32 {
        EDGE + device as f32 * self.stride()
    }

    pub fn width(self, count: usize) -> f32 {
        self.left(count) + EDGE - GAP
    }

    /// Overscan by one device on both sides. Clamp to the new end after a deletion.
    pub fn visible(self, count: usize, offset: f32, width: f32) -> Range<usize> {
        let left = offset.clamp(0., (self.width(count) - width).max(0.));
        let start = (left / self.stride()).floor() as usize;
        let end = ((left + width) / self.stride()).ceil() as usize;
        start.saturating_sub(1)..(end + 1).min(count)
    }

    /// Gaps are insert indices. The instrument is always before gap zero.
    pub fn gap(self, x: f32, instrument: bool, len: usize) -> usize {
        let first = self.left(usize::from(instrument));
        ((x - first + GAP * 0.5) / self.stride())
            .round()
            .clamp(0., len as f32) as usize
    }
}

/// Speed per UI tick, rising smoothly near either edge.
pub fn edge_scroll(x: f32, width: f32) -> f32 {
    let margin = 40_f32.min(width / 3.);
    if x < 0. || x > width {
        0.
    } else {
        ((x - width + margin).max(0.) - (margin - x).max(0.)) * 0.65
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/mixer/chain/layout.rs"]
mod tests;
