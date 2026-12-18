use super::*;
use gpui::{point, px};

#[test]
fn rows_follow_the_scrolled_band_with_margin() {
    let row = crate::playlist::lane::ROW;
    let visible = Visible::new(point(px(0.), px(-10. * row)), 800., 5.5 * row);
    // Keep one row beyond each edge, including a partially visible row.
    assert_eq!(visible.rows(32, row), 9..17);
    assert_eq!(visible.rows(12, row), 9..12);
    assert_eq!(visible.rows(3, row), 3..3);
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
