use super::*;

#[test]
fn only_native_f32_at_the_negotiated_rate_is_accepted() {
    let valid = interleaved(2, 48_000.0);
    assert!(native_float(&valid, 48_000.0));
    assert!(!native_float(&valid, 48_000.1));
    let mut planar = valid;
    planar.mFormatFlags |= kAudioFormatFlagIsNonInterleaved;
    assert!(!native_float(&planar, 48_000.0));
    planar.mBytesPerFrame = 4;
    planar.mBytesPerPacket = 4;
    assert!(native_float(&planar, 48_000.0));
    for change in [
        (|f: &mut AudioStreamBasicDescription| f.mFormatFlags |= kAudioFormatFlagIsBigEndian)
            as fn(&mut AudioStreamBasicDescription),
        |f| f.mFormatFlags = kAudioFormatFlagIsSignedInteger,
        |f| f.mBitsPerChannel = 64,
        |f| f.mChannelsPerFrame = 0,
        |f| f.mFramesPerPacket = 2,
        |f| f.mBytesPerFrame = 4,
        |f| f.mBytesPerPacket = 16,
    ] {
        let mut fmt = valid;
        change(&mut fmt);
        assert!(!native_float(&fmt, 48_000.0));
    }
}

#[test]
fn ordered_stream_ids_and_each_virtual_format_are_required() {
    assert!(parse_streams(&[]).is_err());
    assert!(parse_streams(&[1, 2, 3, 4, 5]).is_err());
    let bytes = [19u32.to_ne_bytes(), 7u32.to_ne_bytes()].concat();
    let ids = parse_streams(&bytes).unwrap();
    assert_eq!(ids, [19, 7]);
    let rate = 48_000.;
    let stereo = interleaved(2, rate);
    assert!(validate_streams(&ids, 4, rate, |_| Ok(stereo)).is_ok());
    assert!(validate_streams(&ids, 2, rate, |_| Ok(stereo)).is_err());
    assert!(validate_streams(&ids, 4, rate, |id| if id == 19 {
        Ok(stereo)
    } else {
        Err(-1)
    })
    .is_err());
    let mut integer = stereo;
    integer.mFormatFlags = kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked;
    for changed in [integer, interleaved(2, 47_999.75)] {
        assert!(validate_streams(&ids, 4, rate, |id| Ok(if id == 19 {
            stereo
        } else {
            changed
        }))
        .is_err());
    }
}
