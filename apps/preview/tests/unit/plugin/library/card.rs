use super::columns;

#[test]
fn cards_fill_the_window_without_shrinking_below_their_readable_width() {
    assert_eq!(columns(300.), 1);
    assert_eq!(columns(720.), 3);
    assert_eq!(columns(4000.), 5);
    for width in 300..1400 {
        let count = columns(width as f32);
        assert!(count == 1 || (width as f32 - 16.) / count as f32 >= 230.);
    }
}
