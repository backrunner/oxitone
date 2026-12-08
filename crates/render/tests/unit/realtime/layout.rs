use super::*;

#[test]
fn mono_downmix_is_half_sum() {
    let l = [1.0, -0.5, 0.25];
    let r = [0.5, 0.5, -0.25];
    let mut out = [0.0; 3];
    stereo_to_device(&l, &r, &mut out, 1);
    assert_eq!(out, [0.75, 0.0, 0.0]);
}

#[test]
fn stereo_interleaves() {
    let l = [1.0, 2.0];
    let r = [3.0, 4.0];
    let mut out = [0.0; 4];
    stereo_to_device(&l, &r, &mut out, 2);
    assert_eq!(out, [1.0, 3.0, 2.0, 4.0]);
}

#[test]
fn extra_channels_are_zeroed() {
    let l = [1.0];
    let r = [2.0];
    let mut out = [9.0; 6];
    stereo_to_device(&l, &r, &mut out, 6);
    assert_eq!(out, [1.0, 2.0, 0.0, 0.0, 0.0, 0.0]);
}
