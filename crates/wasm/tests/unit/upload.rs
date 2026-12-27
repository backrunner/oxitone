use super::*;
use oxitone_render::wav::{WavBitDepth, WavWriter};
use serde_json::json;
use std::io::Cursor;
use std::path::Path;

fn wav() -> Vec<u8> {
    let mut writer = WavWriter::from_writer(
        Cursor::new(Vec::new()),
        Path::new("staging.wav"),
        48_000,
        WavBitDepth::Float32,
        None,
        128,
    )
    .unwrap();
    writer
        .write_block(&[1.125, -1.0 / 524_288.0], &[-1.25, 0.125])
        .unwrap();
    writer.into_inner().unwrap().into_inner()
}

fn command(engine: &mut Engine, request: Value, bytes: &[u8]) -> Result<Value, OxitoneError> {
    engine.command(serde_json::from_value(request).unwrap(), bytes)
}

#[test]
fn import_is_atomic_and_matches_a_single_command() {
    let bytes = wav();
    let expected = Engine::new()
        .unwrap()
        .store_sample(bytes.as_slice().into(), SampleFormat::Wav)
        .unwrap();
    let mut engine = Engine::new().unwrap();
    let request = |offset: usize| {
        json!({
            "protocolVersion":"1.0", "type":"importSampleChunk", "format":"wav",
            "offset":offset, "totalBytes":bytes.len()
        })
    };
    for (start, end) in [(0, 13), (13, bytes.len() - 1)] {
        assert_eq!(
            command(&mut engine, request(start), &bytes[start..end]).unwrap(),
            Value::Null
        );
        assert!(engine.assets.is_empty());
    }
    let last = bytes.len() - 1;
    assert_eq!(
        command(&mut engine, request(last), &bytes[last..]).unwrap(),
        expected
    );
    assert!(engine.upload.is_none());
    assert_eq!(engine.assets.len(), 1);
    assert!(engine
        .assets
        .contains_key(expected["sha256"].as_str().unwrap()));
    assert!(engine
        .import_chunk(&[0, 0], SampleFormat::Wav, 0, 2)
        .is_err());
    assert!(engine.upload.is_none());
    assert_eq!(engine.assets.len(), 1);
}

#[test]
fn malformed_or_interrupted_uploads_are_discarded() {
    let mut engine = Engine::new().unwrap();
    let bytes = wav();
    let len = bytes.len();
    let start = |engine: &mut Engine| {
        engine
            .import_chunk(&bytes[..4], SampleFormat::Wav, 0, len)
            .unwrap();
        assert!(engine.upload.is_some());
    };
    for (offset, total, format, count) in [
        (3, len, SampleFormat::Wav, 4),
        (5, len, SampleFormat::Wav, 4),
        (4, len - 1, SampleFormat::Wav, 4),
        (4, len, SampleFormat::Aiff, 4),
        (4, len, SampleFormat::Wav, 0),
        (4, len, SampleFormat::Wav, len),
        (usize::MAX, len, SampleFormat::Wav, 1),
        (0, MAX_SAMPLE_BYTES + 1, SampleFormat::Wav, 1),
    ] {
        start(&mut engine);
        assert!(engine
            .import_chunk(&bytes[..count], format, offset, total)
            .is_err());
        assert!(engine.upload.is_none());
        assert!(engine
            .import_chunk(&bytes[4..], SampleFormat::Wav, 4, len)
            .is_err());
    }
    for kind in ["cancelSampleImport", "state"] {
        start(&mut engine);
        let _ = command(
            &mut engine,
            json!({"protocolVersion":"1.0","type":kind}),
            &[],
        );
        assert!(engine.upload.is_none());
    }
    assert!(engine.assets.is_empty());
    start(&mut engine);
    engine
        .import_chunk(&bytes, SampleFormat::Wav, 0, len)
        .unwrap();
    assert!(engine.upload.is_none());
    assert_eq!(engine.assets.len(), 1);
}

#[test]
fn a_new_command_expires_export_bytes_and_bad_versions_cancel_the_upload() {
    let mut engine = Engine::new().unwrap();
    engine.binary = wav();
    let chunk = |version: &str, offset| {
        json!({
            "protocolVersion":version, "type":"importSampleChunk", "format":"wav",
            "offset":offset, "totalBytes":8
        })
    };
    command(&mut engine, chunk("1.0", 0), b"RIFF").unwrap();
    assert_eq!(engine.binary.capacity(), 0);
    assert!(engine.upload.is_some());
    assert!(command(&mut engine, chunk("2.0", 4), &[0; 4]).is_err());
    assert!(engine.upload.is_none());
}
