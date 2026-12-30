//! One vertical layout per mixer bank. Keep every pan, fader and footer aligned
//! with the pinned Master, even when names wrap or one channel has a long chain.
use crate::mixer::inserts::rack_plan::{height_bound, FIRST_WELL_ROW, INSET, LINE, ROW, TALL};

pub(super) const HEADER: f32 = 38.;
pub(super) const OUTPUT: f32 = 24.;
const FIXED: f32 = 3. + HEADER + OUTPUT + 32. + 28.;
pub(super) const MINIMUM: f32 = FIXED + INSET + TALL + 106.;

#[derive(Clone, Copy)]
pub struct Geometry {
    pub height: f32,
    pub source: f32,
    pub rack: f32,
    pub meter: f32,
}

impl Geometry {
    pub fn fit(
        height: f32,
        source: f32,
        editable: bool,
        contents: impl Iterator<Item = (usize, usize)>,
    ) -> Self {
        let height = height.max(MINIMUM);
        let free = height - FIXED;
        let first = source + INSET;
        let needed = contents
            .map(|(inserts, sends)| height_bound(source, inserts, editable, sends))
            .fold(first, f32::max);
        // A short dock keeps the source and a usable throw. Grow the rack
        // continuously, so revealing another slot never shortens the fader.
        // Leave a small gap under the last row once everything fits.
        let available = (free - first - 122.).max(0.);
        let extra = (available - FIRST_WELL_ROW - 12.).max(0.) * 0.35;
        let budget = first + available.min(FIRST_WELL_ROW) + extra.min(7. * (ROW + LINE));
        let rack = budget.min(needed + 5.);
        Self {
            height,
            source,
            rack,
            meter: free - rack,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/mixer/strip/geometry.rs"]
mod tests;
