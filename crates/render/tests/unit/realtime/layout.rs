use super::*;

#[test]
fn mono_downmix_is_half_sum() {
    let l = [1.0, -0.5, 0.25];
    let r = [0.5, 0.5, -0.25];
    let mut out = [0.0; 3];
    DeviceLayout::new(1, None).write(&l, &r, &mut out);
    assert_eq!(out, [0.75, 0.0, 0.0]);
}

#[test]
fn stereo_interleaves() {
    let l = [1.0, 2.0];
    let r = [3.0, 4.0];
    let mut out = [0.0; 4];
    DeviceLayout::new(2, None).write(&l, &r, &mut out);
    assert_eq!(out, [1.0, 3.0, 2.0, 4.0]);
}

#[test]
fn extra_channels_are_zeroed() {
    let l = [1.0];
    let r = [2.0];
    let mut out = [9.0; 6];
    DeviceLayout::new(6, None).write(&l, &r, &mut out);
    assert_eq!(out, [1.0, 2.0, 0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn preferred_outputs_are_honoured_and_invalid_pairs_fall_back() {
    for (n, pair, expected) in [
        (6, [4, 2], vec![0., 0., -2., 0., 1.25, 0.]),
        (2, [1, 0], vec![-2., 1.25]),
        (2, [0, 2], vec![1.25, -2.]),
        (2, [1, 1], vec![1.25, -2.]),
    ] {
        let mut out = vec![9.; n];
        DeviceLayout::new(n, Some(pair)).write(&[1.25], &[-2.], &mut out);
        assert_eq!(out, expected);
    }
}

#[test]
fn mono_average_does_not_overflow_a_finite_pair() {
    let mut out = [0.];
    DeviceLayout::new(1, None).write(&[f32::MAX], &[f32::MAX], &mut out);
    assert_eq!(out, [f32::MAX]);
}
