use super::*;

fn atom(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let size = (body.len() + 8) as u32;
    [&size.to_be_bytes()[..], name, body].concat()
}

fn header(version: u8, value: u32) -> Vec<u8> {
    let mut bytes = vec![0; if version == 0 { 12 } else { 20 }];
    bytes[0] = version;
    bytes.extend_from_slice(&value.to_be_bytes());
    bytes
}

fn track(id: u32, version: u8, duration: u64, edits: &[(u64, i64)]) -> Vec<u8> {
    let mut media = header(version, 44_100);
    let mut list = vec![version, 0, 0, 0];
    list.extend_from_slice(&(edits.len() as u32).to_be_bytes());
    let field = if version == 0 { 4 } else { 0 };
    media.extend_from_slice(&duration.to_be_bytes()[field..]);
    for (length, offset) in edits {
        list.extend_from_slice(&length.to_be_bytes()[field..]);
        list.extend_from_slice(&offset.to_be_bytes()[field..]);
        list.extend_from_slice(&0x1_0000u32.to_be_bytes());
    }
    let mut body = atom(b"tkhd", &header(version, id));
    if !edits.is_empty() {
        body.extend(atom(b"edts", &atom(b"elst", &list)));
    }
    body.extend(atom(b"mdia", &atom(b"mdhd", &media)));
    atom(b"trak", &body)
}

fn tags(smpb: &[u8]) -> Vec<u8> {
    let mut item = atom(b"name", b"\0\0\0\0iTunSMPB");
    item.extend(atom(b"data", &[&[0; 8][..], smpb].concat()));
    let list = atom(b"ilst", &atom(b"----", &item));
    atom(b"udta", &atom(b"meta", &[&[0; 4][..], &list].concat()))
}

fn movie(version: u8, timescale: u32, track: Vec<u8>, metadata: Vec<u8>) -> Vec<u8> {
    let mut body = atom(b"mvhd", &header(version, timescale));
    body.extend(track);
    body.extend(metadata);
    atom(b"moov", &body)
}

#[test]
fn single_edit_uses_selected_track_and_both_clocks() {
    for version in [0, 1] {
        let mut tracks = track(2, version, 75_000, &[(800, 10)]);
        tracks.extend(track(7, version, 45_161, &[(1001, 1024)]));
        let bytes = movie(version, 1000, tracks, vec![]);
        // The movie duration rounds to 44,144 frames. The media ends seven
        // samples earlier, before the padded end of the last decoded block.
        assert_eq!(playable_frames(&bytes, 7, 44_100, 46_080), 1024..45_161);
        assert_eq!(playable_frames(&bytes, 2, 44_100, 75_000), 10..35_290);
        assert_eq!(playable_frames(&bytes, 1, 44_100, 320), 0..320);
    }
}

#[test]
fn handles_leading_empty_edit_and_pretrimmed_pcm() {
    let bytes = movie(
        1,
        44_100,
        track(1, 1, 45_161, &[(400, -1), (44_137, 1024)]),
        vec![],
    );
    assert_eq!(playable_frames(&bytes, 1, 44_100, 46_080), 1024..45_161);
    assert_eq!(playable_frames(&bytes, 1, 44_100, 44_137), 0..44_137);
    let no_edit = movie(0, 44_100, track(1, 0, 45_161, &[]), vec![]);
    assert_eq!(playable_frames(&no_edit, 1, 44_100, 46_080), 0..45_161);
}

#[test]
fn apple_trim_is_applied_once_and_only_to_real_metadata() {
    let metadata = tags(b" 00000000 00000840 00000357 000000000000AC69 ");
    let bytes = movie(0, 44_100, track(1, 0, 47_104, &[]), metadata.clone());
    assert_eq!(playable_frames(&bytes, 1, 44_100, 47_104), 2112..46_249);
    assert_eq!(playable_frames(&bytes, 1, 44_100, 44_992), 0..44_137);
    assert_eq!(playable_frames(&bytes, 1, 44_100, 44_137), 0..44_137);
    let edited = movie(
        0,
        1000,
        track(1, 0, 47_104, &[(1001, 2112)]),
        metadata.clone(),
    );
    assert_eq!(playable_frames(&edited, 1, 44_100, 47_104), 2112..46_249);
    let decoy = movie(
        0,
        44_100,
        track(1, 0, 47_104, &[]),
        atom(b"mdat", &metadata),
    );
    assert_eq!(playable_frames(&decoy, 1, 44_100, 47_104), 0..47_104);
}

#[test]
fn short_headers_large_sizes_and_overflow_do_not_create_invalid_slices() {
    let mut bytes = movie(1, 0, track(3, 1, u64::MAX, &[(u64::MAX, i64::MAX)]), vec![]);
    for n in 0..=bytes.len() {
        assert_eq!(playable_frames(&bytes[..n], 3, 192_000, 300), 0..300);
    }
    let len = (bytes.len() as u64 + 8).to_be_bytes();
    bytes.splice(8..8, len);
    bytes[..4].copy_from_slice(&1u32.to_be_bytes());
    assert_eq!(
        boxes(&bytes, *b"moov").next().unwrap().len(),
        bytes.len() - 16
    );
    bytes[8..16].copy_from_slice(&2u64.to_be_bytes());
    assert!(boxes(&bytes, *b"moov").next().is_none());
}

#[test]
fn aac_m4a_roundtrip_via_afconvert() {
    use crate::decode_bytes;
    use crate::fixtures::{build_wav, sine_interleaved};
    use oxitone_core::{codes, wire::SampleFormat};

    if !std::path::Path::new("/usr/bin/afconvert").exists() {
        eprintln!("afconvert unavailable; skipping m4a fixture test");
        return;
    }
    let dir = std::env::temp_dir().join(format!("oxitone-samples-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let wav_path = dir.join("fixture.wav");
    let m4a_path = dir.join("fixture.m4a");
    let samples = sine_interleaved(8192, 2, 44100, 440.0);
    std::fs::write(&wav_path, build_wav(2, 44100, 16, false, &samples, None)).unwrap();
    let status = std::process::Command::new("afconvert")
        .args(["-f", "m4af", "-d", "aac", "-b", "128000"])
        .arg(&wav_path)
        .arg(&m4a_path)
        .status()
        .unwrap();
    assert!(status.success(), "afconvert failed");
    let bytes = std::fs::read(&m4a_path).unwrap();
    let err = crate::decode_bytes_with_limit(&bytes, SampleFormat::M4a, 512).unwrap_err();
    assert_eq!(err.code, codes::BUDGET_EXCEEDED);
    let decoded = decode_bytes(&bytes, SampleFormat::M4a).unwrap();
    assert_eq!(decoded.sample_rate, 44100);
    assert_eq!(decoded.channels.len(), 2);
    assert_eq!(decoded.frames(), 8192, "AAC priming and tail padding");
    let decoder = decoded.metadata.decoder.expect("decoder recorded");
    assert!(decoder.contains("aac"), "unexpected decoder {decoder}");
    assert!(decoder.starts_with("symphonia 0.6/"));
    assert_eq!(decoded.metadata.sha256, crate::sha256_hex(&bytes));

    let plane = &decoded.channels[0];
    let rms = plane[..1024].iter().map(|s| s * s).sum::<f32>() / 1024.0;
    assert!(
        rms.sqrt() > 0.2,
        "decoded AAC too quiet: rms {}",
        rms.sqrt()
    );
    let _ = std::fs::remove_dir_all(&dir);
}
