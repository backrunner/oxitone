//! Validate the active callback limits without reading any device.
use super::*;

#[test]
fn optional_variable_slice_limit_is_a_frame_count() {
    assert_eq!(slice_ceiling(128, None).unwrap(), 128);
    assert_eq!(slice_ceiling(128, Some(128)).unwrap(), 128);
    assert_eq!(slice_ceiling(128, Some(129)).unwrap(), 129);
    assert_eq!(slice_ceiling(16_383, Some(16_384)).unwrap(), 16_384);
}

#[test]
fn reject_malformed_callback_limits_before_allocating() {
    for (minimum, maximum) in [
        (0, None),
        (128, Some(0)),
        (128, Some(127)),
        (128, Some(16_385)),
        (16_385, None),
    ] {
        assert_eq!(
            slice_ceiling(minimum, maximum).unwrap_err().code,
            codes::DEVICE_UNAVAILABLE
        );
    }
}
