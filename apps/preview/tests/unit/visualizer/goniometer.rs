use super::project;
#[test]
fn polar_unity_and_lissajous_have_distinct_calibration() {
    assert_eq!(project([1., 1.], 1., false), (0.5, 0.));
    assert_eq!(project([1., -1.], 1., false), (0., 0.5));
    assert_eq!(project([0., 1.], 1., false), (0.75, 0.25));
    assert_eq!(project([1., 1.], 1., true), (1., 0.));
    assert_eq!(project([0., 1.], 1., true), (0.5, 0.));
}
#[test]
fn excess_zoom_preserves_polar_angle() {
    let (x, y) = project([0.25, 0.75], 20., false);
    assert!(((x - 0.5).hypot(y - 0.5) - 0.5).abs() < 1e-6);
    assert!(((0.5 - y) / (x - 0.5) - 2.).abs() < 1e-6);
}
