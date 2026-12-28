use super::*;
use crate::export::mp3_sink::Mp3ExportSink;

#[test]
fn core_audio_comment_matches_both_kinds_of_cbr_info_frames() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("exact.mp3");
    for rate in [
        8_000, 11_025, 12_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000,
    ] {
        let n = rate as usize;
        let pcm = vec![0.0625; n];
        for kbps in [8, 192] {
            let mut sink = Mp3ExportSink::create(&path, rate, Some(kbps), None).unwrap();
            sink.write_block(&pcm, &pcm).unwrap();
            sink.finish().unwrap();
            let bytes = std::fs::read(&path).unwrap();
            let len = bytes[6..10]
                .iter()
                .fold(0usize, |acc, b| (acc << 7) | usize::from(*b));
            assert_eq!(len + 10, ID3_SIZE);
            assert_eq!(&bytes[..4], b"ID3\x03");
            assert_eq!(&bytes[10..14], b"COMM");
            assert_eq!(&bytes[20..33], b"\0engiTunSMPB\0");
            let fields: Vec<_> = std::str::from_utf8(&bytes[33..ID3_SIZE - 1])
                .unwrap()
                .split_whitespace()
                .map(|x| u64::from_str_radix(x, 16).unwrap())
                .collect();
            assert_eq!(fields.len(), 12);
            assert_eq!(fields[1], 576);
            assert_eq!(fields[3], u64::from(rate));
            let packet = if rate >= 32_000 { 1152 } else { 576 };
            let offset = ID3_SIZE + if rate >= 32_000 { 36 } else { 21 };
            let count = u32::from_be_bytes(bytes[offset + 8..offset + 12].try_into().unwrap());
            assert_eq!(fields[1] + fields[2] + fields[3], u64::from(count) * packet);
            assert!(cbr_comment(&bytes[ID3_SIZE..], u64::from(rate) + 1, &path).is_err());
        }
    }
}

#[test]
fn vbr_keeps_its_xing_tag_and_malformed_cbr_tags_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vbr.mp3");
    let mut sink = Mp3ExportSink::create(&path, 48_000, None, Some(0.0)).unwrap();
    sink.write_block(&[0.1; 1024], &[0.0; 1024]).unwrap();
    sink.finish().unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[36..40], b"Xing");
    for invalid in [&bytes[..], &bytes[..37], &[], &[0; 192]] {
        assert!(cbr_comment(invalid, 1024, &path).is_err());
    }
}
