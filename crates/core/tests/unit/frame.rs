use super::rescale_frame;

#[test]
fn frame_clock_rounds_half_up_without_losing_integer_precision() {
    assert_eq!(rescale_frame(1, 96_000, 48_000), Some(1));
    assert_eq!(rescale_frame(1, 192_000, 48_000), Some(0));
    assert_eq!(rescale_frame(919, 44_100, 96_000), Some(2001));
    assert_eq!(rescale_frame(u64::MAX, 96_000, 48_000), Some(1 << 63));
    assert_eq!(rescale_frame(u64::MAX, 44_100, 44_100), Some(u64::MAX));
    assert_eq!(rescale_frame(u64::MAX, 44_100, 48_000), None);
    assert_eq!(rescale_frame(0, 0, 1), None);
    assert_eq!(rescale_frame(0, 1, 0), None);
}
