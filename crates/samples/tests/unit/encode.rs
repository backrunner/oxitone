use super::*;
use crate::fixtures;

fn request(path: &Path, output: &Path) -> EncodeOggVorbisRequest {
    EncodeOggVorbisRequest {
        protocol_version: PROTOCOL_VERSION.into(),
        path: path.display().to_string(),
        output: output.display().to_string(),
        quality: Some(0.4),
        start_frame: None,
        frames: None,
    }
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("oxitone-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn tone(dir: &Path, frames: usize) -> std::path::PathBuf {
    let mut interleaved = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        interleaved.push((i as f32 * 0.0626).sin() * 0.5);
        interleaved.push((i as f32 * 0.0313).sin() * 0.25);
    }
    let path = dir.join("tone.wav");
    fs::write(
        &path,
        fixtures::build_wav(2, 44_100, 32, true, &interleaved, None),
    )
    .unwrap();
    path
}

#[cfg(feature = "decode-ogg")]
#[test]
fn round_trips_through_the_importer_at_the_exact_length() {
    let dir = temp_dir("encode-roundtrip");
    let input = tone(&dir, 100_003);
    let output = dir.join("out.ogg");
    let mut req = request(&input, &output);
    req.start_frame = Some(1_000);
    req.frames = Some(88_200);
    let info = encode_ogg_vorbis(&req).unwrap();
    assert_eq!(
        (info.frames, info.channels, info.sample_rate),
        (88_200, 2, 44_100)
    );
    assert_eq!(info.format, SampleFormat::Ogg);
    let decoded = read_sample(&output).unwrap();
    assert_eq!(decoded.metadata.format, SampleFormat::Ogg);
    assert_eq!(
        decoded.channels[0].len(),
        88_200,
        "the decoder honours the stream's end"
    );
    // the audio is the requested range: compare energy-normalized correlation
    let want: Vec<f32> = (1_000..89_200)
        .map(|i| (i as f32 * 0.0626).sin() * 0.5)
        .collect();
    let got = &decoded.channels[0];
    let dot: f64 = want
        .iter()
        .zip(got)
        .map(|(a, b)| f64::from(*a) * f64::from(*b))
        .sum();
    let norm = |x: &[f32]| x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>().sqrt();
    assert!(
        dot / (norm(&want) * norm(got)) > 0.99,
        "decoded audio matches the range"
    );
}

#[test]
fn is_reproducible() {
    let dir = temp_dir("encode-repro");
    let input = tone(&dir, 20_000);
    let a = encode_ogg_vorbis(&request(&input, &dir.join("a.ogg"))).unwrap();
    let b = encode_ogg_vorbis(&request(&input, &dir.join("b.ogg"))).unwrap();
    assert_eq!(a.sha256, b.sha256);
    assert_eq!(a.encoder, "oxivorbis");
    assert_eq!(a.sha256, crate::sha256_hex(&fs::read(&a.path).unwrap()));
}

#[test]
fn rejects_bad_ranges_and_quality() {
    let dir = temp_dir("encode-reject");
    let input = tone(&dir, 1_000);
    let mut req = request(&input, &dir.join("x.ogg"));
    req.start_frame = Some(900);
    req.frames = Some(200);
    assert_eq!(
        encode_ogg_vorbis(&req).unwrap_err().code,
        codes::INVALID_PROJECT
    );
    req.frames = Some(u64::MAX);
    assert_eq!(
        encode_ogg_vorbis(&req).unwrap_err().code,
        codes::INVALID_PROJECT
    );
    let mut req = request(&input, &dir.join("x.ogg"));
    req.quality = Some(1.5);
    assert_eq!(
        encode_ogg_vorbis(&req).unwrap_err().code,
        codes::INVALID_PROJECT
    );
    assert!(!dir.join("x.ogg").exists());
}

#[test]
fn failed_encode_leaves_the_existing_file_untouched() {
    let dir = temp_dir("encode-recovery");
    let input = dir.join("in.wav");
    let output = dir.join("out.ogg");
    fs::write(
        &input,
        fixtures::build_wav(1, 384_000, 32, true, &[0.0; 128], None),
    )
    .unwrap();
    fs::write(&output, b"previous").unwrap();
    let error = encode_ogg_vorbis(&request(&input, &output)).unwrap_err();
    assert_eq!(error.code, codes::ASSET_UNAVAILABLE);
    assert_eq!(fs::read(output).unwrap(), b"previous");
    assert_eq!(fs::read_dir(dir).unwrap().count(), 2);
}
