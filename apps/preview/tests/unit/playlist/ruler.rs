use super::marker_positions;

#[test]
fn adjacent_markers_fit_in_source_order_even_for_unsorted_placements() {
    let result = marker_positions([39., 10., 80., 40., 40., 695.].into_iter(), 0., 570.);
    assert_eq!(
        result,
        [(1, 10., 29.), (0, 39., 1.), (4, 40., 40.), (2, 80., 160.)]
    );
    assert!(result.windows(2).all(|s| s[0].1 + s[0].2 <= s[1].1));
}

#[test]
fn visible_tail_and_offscreen_neighbor_bound_the_displayed_caption() {
    let result = marker_positions([40., 210., 292., 323.].into_iter(), 230., 310.);
    assert_eq!(result, [(1, 210., 82.), (2, 292., 31.)]);
}
