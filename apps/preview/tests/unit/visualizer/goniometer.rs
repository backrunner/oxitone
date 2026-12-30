use super::Mode::{Lissajous, Xy};

#[test]
fn diamond_corners_and_channel_axes_follow_the_sign_of_each_sample() {
    assert_eq!(Lissajous.project([0., 0.], 1.), (0.5, 0.5));
    assert_eq!(Lissajous.project([1., 1.], 1.), (0.5, 0.));
    assert_eq!(Lissajous.project([-1., -1.], 1.), (0.5, 1.));
    assert_eq!(Lissajous.project([1., -1.], 1.), (0., 0.5));
    assert_eq!(Lissajous.project([-1., 1.], 1.), (1., 0.5));
    assert_eq!(Lissajous.labels(), ["−S", "+M", "+S", "−M"]);
    assert_eq!(Lissajous.project([1., 0.], 1.), (0.25, 0.25));
    assert_eq!(Lissajous.project([0., 1.], 1.), (0.75, 0.25));
    assert_eq!(Lissajous.project([-1., 0.], 1.), (0.75, 0.75));
    assert_eq!(Lissajous.project([0., -1.], 1.), (0.25, 0.75));
}

#[test]
fn xy_keeps_independent_lr_axes_and_clips_each_side() {
    assert_eq!(Xy.project([1., 1.], 1.), (1., 0.));
    assert_eq!(Xy.project([0., 1.], 1.), (0.5, 0.));
    assert_eq!(Xy.project([1., 0.], 1.), (1., 0.5));
    assert_eq!(Xy.project([1., -1.], 1.), (1., 1.));
    assert_eq!(Xy.project([0.25, -0.75], 2.), (0.75, 1.));
}

#[test]
fn excess_zoom_preserves_direction_at_all_four_diamond_edges() {
    for pair in [[0.25, 0.75], [-0.25, -0.75], [0.75, 0.25], [-0.75, -0.25]] {
        let (x, y) = Lissajous.project(pair, 16.);
        assert!(((x - 0.5).abs() + (y - 0.5).abs() - 0.5).abs() < 1e-6);
        assert!((((0.5 - y) / (x - 0.5)).abs() - 2.).abs() < 1e-6);
    }
    assert_eq!(Lissajous.project([f32::MAX, -f32::MAX], 16.), (0., 0.5));
}
