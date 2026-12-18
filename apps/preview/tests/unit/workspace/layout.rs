use super::*;

#[test]
fn arrangement_culling_follows_resize_detach_and_scope_height() {
    let layout = PanelLayout::new(1440., 820., 362., 0.54, None);
    assert_eq!(layout.arrangement_limit(920., true), 550.);
    // Before the next layout measurement, the window may already be larger.
    assert_eq!(layout.arrangement_limit(1230., true), 860.);
    assert_eq!(layout.arrangement_limit(920., false), 920.);
    let scopes = PanelLayout::new(1440., 820., 362., 0.54, Some(110.));
    assert_eq!(scopes.arrangement_limit(920., true), 408.);
    assert_eq!(scopes.arrangement_limit(920., false), 778.);
    assert_eq!(scopes.arrangement_limit(320., true), 120.);
}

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

#[test]
fn launch_split_ends_on_complete_strips_at_both_supported_sizes() {
    for width in [1060., 1440., 1680.] {
        let layout = super::PanelLayout::new(width, 840., 362., super::initial_split(width), None);
        let strips = (layout.mixer - 11.) / crate::mixer::model::STRIP_WIDTH;
        assert!((strips - strips.round()).abs() < 0.001);
        assert!(layout.piano >= 500.);
    }
}
