use super::moved;

#[test]
fn moves_keep_every_builder_position_once() {
    assert_eq!(moved(4, 0, 2), [1, 2, 0, 3]);
    assert_eq!(moved(4, 3, 0), [3, 0, 1, 2]);
    assert_eq!(moved(3, 1, 2), [0, 2, 1]);
    assert_eq!(moved(2, 1, 0), [1, 0]);
}
