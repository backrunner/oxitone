use super::{deflection, MARKS};

#[test]
fn printed_marks_are_ordered_and_the_needle_stops_at_both_ends() {
    let marks = MARKS.map(|(db, _)| deflection(db));
    assert!(marks.windows(2).all(|pair| pair[1] - pair[0] > 0.05));
    assert_eq!(marks[0], 0.);
    assert!(deflection(12.) <= 1.02 && deflection(-90.) >= -0.02);
}
