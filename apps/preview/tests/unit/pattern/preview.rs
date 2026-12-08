use super::PatternPreview;

fn preview() -> PatternPreview {
    // Two legato notes, an overlapping pair, a short one and a long tail past the length.
    let notes = [
        (60, 0., 1.),
        (60, 1., 2.),
        (64, 0., 0.75),
        (64, 0.5, 1.25),
        (64, 2.01, 2.02),
        (72, 3., 5.),
    ];
    PatternPreview::build(4., notes.into_iter())
}

#[test]
fn rows_run_from_the_highest_pitch_and_keep_legato_notes_apart() {
    let p = preview();
    assert_eq!(p.span, 12.);
    assert_eq!(p.overhang, 1.);
    let rows: Vec<_> = p.rows.iter().map(|r| r.row).collect();
    assert_eq!(rows, vec![0., 8. / 12., 1.]);
    assert_eq!(p.rows[2].intervals(0, 0., 4.), &[(0., 1.), (1., 2.)]);
    assert_eq!(p.rows[1].intervals(0, 0., 4.), &[(0., 1.25), (2.01, 2.02)]);
}

#[test]
fn coarser_levels_close_small_gaps_and_queries_clip_to_the_window() {
    let p = preview();
    assert_eq!(PatternPreview::level(0.001), 0);
    assert_eq!(PatternPreview::level(1. / 64.), 1);
    let coarse = PatternPreview::level(1.);
    assert_eq!(p.rows[2].intervals(coarse, 0., 4.), &[(0., 2.)]);
    assert_eq!(p.rows[1].intervals(coarse, 0., 4.), &[(0., 2.02)]);
    assert_eq!(p.rows[2].intervals(0, 1., 1.5), &[(1., 2.)]);
    assert_eq!(p.rows[0].intervals(0, 4.5, 6.), &[(3., 5.)]);
    assert!(p.rows[0].intervals(0, 5., 6.).is_empty());
}
