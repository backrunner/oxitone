use super::thumb;
#[test]
fn scrollbar_maps_content_edges_and_clamps_stale_offsets() {
    assert_eq!(thumb(100., 100., 300., 0.), (0., 25.));
    assert_eq!(thumb(100., 100., 300., -300.), (75., 25.));
    assert_eq!(thumb(100., 100., 300., -900.), (75., 25.));
    assert_eq!(thumb(100., 100., 0., 0.), (0., 100.));
}
