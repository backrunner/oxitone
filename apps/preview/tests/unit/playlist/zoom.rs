use super::offset;

#[test]
fn pointer_and_center_keep_their_beat_and_clamp_at_the_edges() {
    for anchor in [0., 30., 400., 800.] {
        let start = offset(10., 15., 500., anchor, 800., 240.);
        assert!(((500. + anchor) / 10. - (start + anchor) / 15.).abs() < 0.001);
        assert!((offset(15., 10., start, anchor, 800., 240.) - 500.).abs() < 0.001);
    }
    assert_eq!(offset(20., 10., 0., 100., 800., 300.), 0.);
    assert_eq!(offset(20., 10., 800., 400., 800., 80.), 0.);
    assert_eq!(offset(20., 10., 2900., 0., 800., 190.), 1100.);
}
