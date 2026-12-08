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
