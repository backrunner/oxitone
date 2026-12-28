use super::*;

#[test]
fn crc_and_frame_accounting_reject_incomplete_output() {
    assert_eq!(update_crc(0, b"123456789"), 0xbb3d);
    let path = Path::new("incomplete.mp3");
    let mut tag = LowRateInfo::new(48_000, 32).unwrap();
    assert!(tag.observe(&[0, 0, 0], path).is_err());
    let mut tag = LowRateInfo::new(48_000, 32).unwrap();
    tag.observe(&[0xff, 0xfb, 0x14], path).unwrap();
    assert!(tag.finish(1, path).is_err());
}

#[test]
fn oversized_info_frame_is_only_needed_when_the_tag_would_not_fit() {
    for (hz, low, normal) in [
        (8000, 16, 24),
        (16000, 32, 40),
        (32000, 40, 48),
        (48000, 48, 64),
    ] {
        assert!(LowRateInfo::new(hz, low).is_some());
        assert!(LowRateInfo::new(hz, normal).is_none());
    }
}

#[cfg(any(feature = "compressed-decode", feature = "decode-mp3"))]
#[test]
fn tiny_cbr_frames_keep_audio_bitrate_and_decode_to_the_input_length() {
    use crate::export::mp3_comment::ID3_SIZE;
    use crate::export::mp3_sink::Mp3ExportSink;
    use oxitone_core::wire::SampleFormat;
    use oxitone_samples::decode_bytes;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("low.mp3");
    for rate in [8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000] {
        let kbps = if rate < 32000 { 8 } else { 32 };
        for n in [1, 575, 576, 577, 1152, 4097, rate as usize + 37] {
            let mut sink = Mp3ExportSink::create(&path, rate, Some(kbps), None).unwrap();
            let pcm: Vec<_> = (0..n).map(|i| (i as f32 * 0.04).sin() * 0.4).collect();
            for block in pcm.chunks(61) {
                sink.write_block(block, block).unwrap();
            }
            assert_eq!(sink.finish().unwrap(), n as u64);
            let bytes = std::fs::read(&path).unwrap();
            let offset = ID3_SIZE + if rate >= 32000 { 36 } else { 21 };
            assert_eq!(&bytes[offset..offset + 4], b"Info");
            let first = ID3_SIZE + LowRateInfo::new(rate, kbps).unwrap().reserved() as usize;
            assert_eq!(bytes[first + 2] >> 4, 1, "lowest audio bitrate");
            let decoded = decode_bytes(&bytes, SampleFormat::Mp3).unwrap();
            assert_eq!(decoded.frames() as usize, n, "rate={rate}, n={n}");
            assert_eq!(decoded.sample_rate, rate);
        }
    }
}
