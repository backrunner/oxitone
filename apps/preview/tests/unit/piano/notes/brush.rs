use super::{intersects, stroke_cells};
#[test]
fn brush_fills_fast_vertical_and_diagonal_strokes_in_both_directions() {
    let vertical = stroke_cells((2.5, 20.5), (2.5, 30.5));
    assert_eq!(vertical.len(), 11);
    for row in 20..=30 {
        assert!(vertical.contains(&(2, row)));
    }
    let diagonal = stroke_cells((0.5, 0.5), (10.5, 10.5));
    assert_eq!(diagonal.len(), 11);
    assert_eq!(diagonal, stroke_cells((10.5, 10.5), (0.5, 0.5)));
    let mut segmented = stroke_cells((0.5, 0.5), (5.5, 5.5));
    segmented.extend(stroke_cells((5.5, 5.5), (10.5, 10.5)));
    assert_eq!(segmented, diagonal);
    assert_eq!(stroke_cells((0.5, 0.5), (1e6, 0.5)).len(), 4096);
}
#[test]
fn fast_eraser_strokes_hit_crossed_notes_but_not_the_whole_bounding_box() {
    assert!(intersects((0., 0.), (100., 100.), (49., 49., 51., 51.)));
    assert!(!intersects((0., 0.), (100., 100.), (49., 10., 51., 12.)));
    assert!(intersects((0., 5.), (100., 5.), (49., 4., 51., 6.)));
    assert!(!intersects((0., 5.), (100., 5.), (49., 6., 51., 9.)));
}
