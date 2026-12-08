use super::*;
#[test]
fn split_has_useful_travel_and_preserves_minimum_visible_regions() {
    let left = PanelLayout::new(1060., 560., 800., 0., None);
    let right = PanelLayout::new(1060., 560., 10., 1., None);
    assert!(right.piano - left.piano > 300.);
    assert!(left.height - left.editor - DIVIDER >= 120.);
    assert_eq!(right.editor, 220.);
    assert!((left.piano + left.mixer + DIVIDER - 1060.).abs() < 0.01);
    let tiny = PanelLayout::new(300., 190., 800., 1., Some(300.));
    assert!(tiny.piano > 0. && tiny.mixer > 0. && tiny.editor > 0.);
}
