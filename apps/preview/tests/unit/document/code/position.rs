use super::Position;

#[test]
fn remote_changes_rebase_cursors_and_keep_selection_direction() {
    let mut place = Position {
        selections: vec![(1..1, false), (3..6, true), (8..8, false)],
        scroll: Default::default(),
    };
    place.adjust(&(3..6), "🎹");
    assert_eq!(
        place.selections,
        [(1..1, false), (3..7, true), (9..9, false)]
    );
    place.adjust(&(0..0), "xx");
    assert_eq!(
        place.selections,
        [(3..3, false), (5..9, true), (11..11, false)]
    );
    place.adjust(&(4..10), "");
    assert_eq!(
        place.selections,
        [(3..3, false), (4..4, true), (5..5, false)]
    );
}

#[test]
fn a_caret_inside_a_replacement_stays_on_a_character_boundary() {
    let mut place = Position {
        selections: vec![(3..3, false)],
        scroll: Default::default(),
    };
    place.adjust(&(1..7), "🎚");
    assert_eq!(place.selections, [(1..1, false)]);
}
