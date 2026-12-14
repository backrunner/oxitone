use super::{edge_scroll, Layout};

#[test]
fn short_mixers_keep_the_strip_header_reachable() {
    assert_eq!(Layout::for_mixer(460., None), Layout::Devices);
    assert_eq!(Layout::for_mixer(320., None), Layout::Compact);
    assert_eq!(
        Layout::for_mixer(320., Some(Layout::Devices)),
        Layout::Devices
    );
    assert_eq!(
        Layout::for_mixer(220., Some(Layout::Devices)),
        Layout::Compact
    );
}

#[test]
fn channel_source_is_never_a_destination_and_buses_start_at_zero() {
    for mode in [Layout::Compact, Layout::Devices] {
        assert_eq!(mode.gap(mode.left(0) + 100., true, 3), 0);
        for source in [true, false] {
            for i in 0..25 {
                let left = mode.left(i + usize::from(source));
                assert_eq!(mode.gap(left + 4., source, 25), i);
                assert_eq!(mode.gap(left + mode.stride() - 16., source, 25), i + 1);
            }
            assert_eq!(mode.gap(10000., source, 25), 25);
        }
    }
}

#[test]
fn paints_only_the_viewport_and_reclamps_after_deletion() {
    for layout in [Layout::Devices, Layout::Compact] {
        assert_eq!(layout.visible(0, 0., 800.), 0..0);
        let many = layout.visible(1000, layout.left(450), 1060.);
        assert!(many.contains(&450) && many.len() <= 11);
        let tail = layout.visible(8, layout.left(450), 1060.);
        assert!(tail.contains(&7) && tail.end == 8);
        assert_eq!(layout.visible(3, 1900., 1060.), 0..3);
    }
}

#[test]
fn only_edges_inside_the_viewport_scroll() {
    assert!(edge_scroll(2., 500.) < edge_scroll(20., 500.));
    assert!(edge_scroll(492., 500.) > 0.);
    for x in [-10., 250., 505.] {
        assert_eq!(edge_scroll(x, 500.), 0.);
    }
}
