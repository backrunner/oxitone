use super::Layout;

#[test]
fn narrow_panels_cycle_through_tape_and_plots_without_rearranging_wide_panels() {
    let first = Layout::new(440., 2, true, 0);
    assert!(first.visible(0));
    assert!(!first.visible(1));
    assert!(!first.visible(2));
    assert_eq!(first.adjacent(false), 2);
    assert_eq!(first.adjacent(true), 1);
    let last = Layout::new(719., 2, true, 2);
    assert!(last.visible(2));
    assert_eq!(last.adjacent(true), 0);
    for (width, columns) in [(720., 2), (1040., 3)] {
        let wide = Layout::new(width, 2, true, 1);
        assert_eq!(wide.columns, columns);
        assert!((0..3).all(|i| wide.visible(i)));
    }
}

#[test]
fn changing_plot_count_clamps_a_previously_selected_page() {
    let two = Layout::new(440., 2, false, 4);
    assert!(two.visible(1));
    assert!(!two.visible(2));
    let one = Layout::new(440., 1, false, 1);
    assert!(one.visible(0));
    assert_eq!(one.adjacent(false), 0);
    assert_eq!(one.adjacent(true), 0);
    assert!(!Layout::new(440., 0, false, 0).visible(0));
}
