use super::{placement, Handle};
use gpui::{point, px, size, Bounds};

fn marker(x: f32, y: f32) -> Handle {
    Handle {
        label: String::new(),
        position: (x, y),
        color: 0,
        x: None,
        y: None,
        auxiliary: None,
    }
}

#[test]
fn short_band_captions_clear_the_split_handles_and_follow_gain_edits() {
    let chart = Bounds::new(point(px(25.), px(72.)), size(px(300.), px(80.)));
    let band = Bounds::new(point(px(125.), px(72.)), size(px(100.), px(80.)));
    let mut points = vec![marker(1. / 3., 0.2), marker(2. / 3., 0.2), marker(0.5, 0.5)];
    assert_eq!(
        placement(px(24.), chart, band, &points),
        Some(point(px(163.), px(80.)))
    );
    points[2].position.1 = 0.15;
    assert_eq!(
        placement(px(24.), chart, band, &points),
        Some(point(px(163.), px(132.)))
    );
    assert!(placement(px(96.), chart, band, &points).is_none());
}
