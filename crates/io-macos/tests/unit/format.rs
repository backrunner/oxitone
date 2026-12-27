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
