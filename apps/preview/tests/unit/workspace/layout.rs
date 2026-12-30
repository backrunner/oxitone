use super::*;

#[test]
fn both_sidebars_leave_the_arrangement_and_split_dock_reachable() {
    for viewport in [1060., 1080., 1280., 1440., 1920., 2560.] {
        for browser in [None, Some(MIN_BROWSER), Some(240.), Some(360.)] {
            for code in [None, Some(MIN_CODE), Some(520.), Some(960.)] {
                let layout = WorkspaceWidths::new(viewport, browser, code);
                assert!(layout.desktop >= MIN_DESKTOP);
                let mut total = layout.desktop + 2. * crate::ui::island::GUTTER;
                for (actual, preferred, min) in [
                    (layout.browser, browser, MIN_BROWSER),
                    (layout.code, code, MIN_CODE),
                ] {
                    assert_eq!(actual.is_some(), preferred.is_some());
                    if let Some(width) = actual {
                        assert!(width >= min && width <= preferred.unwrap());
                        total += DIVIDER + width;
                    }
                }
                assert_eq!(total, viewport);
            }
        }
    }
    let wide = WorkspaceWidths::new(1920., Some(360.), Some(960.));
    assert_eq!((wide.browser, wide.code), (Some(360.), Some(960.)));
    assert_eq!(
        WorkspaceWidths::new(1060., None, Some(520.)).code,
        Some(520.)
    );
}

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
