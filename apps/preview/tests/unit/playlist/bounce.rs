use super::{reveal, ROW};

#[test]
fn a_new_row_scrolls_into_view_only_when_it_is_hidden() {
    let height = 4. * ROW;
    // Already visible: nothing moves.
    assert_eq!(reveal(0., height, 3), 0.);
    assert_eq!(reveal(-2. * ROW, height, 4), -2. * ROW);
    // Below the viewport: it becomes the last visible row.
    assert_eq!(reveal(0., height, 9), -6. * ROW);
    // Above the viewport: it becomes the first.
    assert_eq!(reveal(-5. * ROW, height, 2), -2. * ROW);
    // A viewport shorter than one row still starts at the row.
    assert_eq!(reveal(0., ROW / 2., 3), -3. * ROW);
}
