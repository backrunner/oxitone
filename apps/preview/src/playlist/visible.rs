//! Viewport culling: only rows and clips near the visible Playlist area become elements.
//! Offscreen rows keep their height through spacers, so scroll extents never change.
use gpui::{Pixels, Point};
use std::ops::Range;

/// Content kept beyond each viewport edge. Render reads the same offset layout applies and
/// callers pass upper bounds for the viewport size, so this only absorbs offset clamping.
const MARGIN_X: f32 = 160.;
const MARGIN_Y: f32 = crate::playlist::lane::ROW;

/// Visible lane content in pixels, relative to the lanes' top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visible {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Visible {
    /// `offset` is the scroll handle's non-positive offset; `width`/`height` must not be smaller
    /// than the lane viewport. A zero height (unknown) keeps every row.
    pub fn new(offset: Point<Pixels>, width: f32, height: f32) -> Self {
        let left = -f32::from(offset.x);
        let top = -f32::from(offset.y);
        Self {
            left: left - MARGIN_X,
            right: left + width + MARGIN_X,
            top: top - MARGIN_Y,
            bottom: if height > 0. {
                top + height + MARGIN_Y
            } else {
                f32::INFINITY
            },
        }
    }

    /// Indices of `count` rows of `height` pixels that intersect the visible band.
    pub fn rows(&self, count: usize, height: f32) -> Range<usize> {
        let first = (self.top / height).floor().max(0.) as usize;
        let last = if self.bottom.is_finite() {
            (self.bottom / height).ceil().max(0.) as usize
        } else {
            count
        };
        first.min(count)..last.min(count).max(first.min(count))
    }

    /// Whether the horizontal pixel range `[start, end]` reaches the visible band.
    pub fn spans(&self, start: f32, end: f32) -> bool {
        end >= self.left && start <= self.right
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px};

    #[test]
    fn rows_follow_the_scrolled_band_with_margin() {
        let visible = Visible::new(point(px(0.), px(-560.)), 800., 300.);
        // 560 - 56 = 504 → row 9; 560 + 300 + 56 = 916 → row 17 (exclusive, ceil).
        assert_eq!(visible.rows(32, 56.), 9..17);
        assert_eq!(visible.rows(12, 56.), 9..12);
        assert_eq!(visible.rows(3, 56.), 3..3);
    }

    #[test]
    fn unmeasured_viewport_keeps_every_row() {
        let visible = Visible::new(point(px(0.), px(0.)), 800., 0.);
        assert_eq!(visible.rows(32, 56.), 0..32);
    }

    #[test]
    fn clips_outside_the_horizontal_band_are_culled() {
        let visible = Visible::new(point(px(-1000.), px(0.)), 500., 300.);
        assert!(visible.spans(780., 840.));
        assert!(visible.spans(0., 2000.));
        assert!(visible.spans(1600., 1700.));
        assert!(!visible.spans(0., 839.));
        assert!(!visible.spans(1661., 1900.));
    }
}
