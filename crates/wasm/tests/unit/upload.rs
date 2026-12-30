use super::*;
use oxitone_render::wav::{WavBitDepth, WavWriter};
use oxitone_samples::CacheKey;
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

fn inspected(bytes: &[u8]) -> SampleInfo {
    let decoded = oxitone_samples::decode_bytes_with_limit(bytes, SampleFormat::Wav, 1024).unwrap();
    oxitone_samples::sample_info(&decoded)
}

fn stage_request(info: &SampleInfo, offset: usize, total: usize) -> Value {
    json!({
        "protocolVersion": "1.0", "type": "stageSampleChunk",
        "info": info, "offset": offset, "totalBytes": total,
    })
}

#[test]
fn playback_staging_publishes_only_matching_complete_bytes() {
    let bytes = wav();
    let info = inspected(&bytes);
    let mut engine = Engine::new().unwrap();
    let len = bytes.len();
    for start in (0..len).step_by(11) {
        let end = (start + 11).min(len);
        let result = command(
            &mut engine,
            stage_request(&info, start, len),
            &bytes[start..end],
        )
        .unwrap();
        if end < len {
            assert!(result.is_null());
            assert!(engine.assets.is_empty());
        } else {
            assert_eq!(result, info.sha256);
        }
    }
    let mut conflict = info.clone();
    conflict.frames += 1;
    assert!(engine.stage_chunk(&bytes, conflict, 0, len).is_err());
    let mut changed = bytes.clone();
    changed[len - 1] ^= 1;
    assert!(engine.stage_chunk(&changed, info.clone(), 0, len).is_err());
    assert!(engine.upload.is_none());
    assert_eq!(engine.assets[&info.sha256].info, info);
    let sample = serde_json::from_value(json!({
        "id":"smp_staged", "assetUri":"staged.wav", "sha256":info.sha256, "format":"wav",
        "sampleRate":48000, "frames":"2", "channels":2,
    }))
    .unwrap();
    let asset = &engine.assets[&info.sha256];
    asset.validate(&sample).unwrap();
    let key = CacheKey::new(&sample, 48000).unwrap();
    asset.prepare(&engine.cache, &sample, key).unwrap();
}

#[test]
fn staging_and_direct_imports_cannot_share_an_upload() {
    let bytes = wav();
    let info = inspected(&bytes);
    let len = bytes.len();
    let mut engine = Engine::new().unwrap();
    let start = |engine: &mut Engine| {
        engine
            .stage_chunk(&bytes[..1], info.clone(), 0, len)
            .unwrap();
    };
    start(&mut engine);
    assert!(engine
        .import_chunk(&bytes[1..], SampleFormat::Wav, 1, len)
        .is_err());
    assert!(engine.upload.is_none());
    engine
        .import_chunk(&bytes[..1], SampleFormat::Wav, 0, len)
        .unwrap();
    assert!(engine
        .stage_chunk(&bytes[1..], info.clone(), 1, len)
        .is_err());
    assert!(engine.upload.is_none());
    start(&mut engine);
    let mut changed = info.clone();
    changed.decoder.push_str("-other");
    assert!(engine.stage_chunk(&bytes[1..], changed, 1, len).is_err());
    assert!(engine.upload.is_none());
    assert!(engine.assets.is_empty());
}

#[test]
fn raw_staging_metadata_cannot_bypass_memory_or_decode_validation() {
    let bytes = wav();
    let info = inspected(&bytes);
    let mut engine = Engine::new().unwrap();
    for (frames, channels, version, code) in [
        (u64::MAX, 2, "1.0", codes::BUDGET_EXCEEDED),
        (0, 2, "1.0", codes::ASSET_UNAVAILABLE),
        (2, 1, "1.0", codes::ASSET_UNAVAILABLE),
        (2, 2, "2.0", codes::PROTOCOL_VERSION_UNSUPPORTED),
    ] {
        let mut bad = info.clone();
        bad.frames = frames;
        bad.channels = channels;
        bad.protocol_version = version.into();
        let err = engine.stage_chunk(&bytes, bad, 0, bytes.len()).unwrap_err();
        assert_eq!(err.code, code);
        assert!(engine.assets.is_empty());
    }
    let mut forged = info.clone();
    forged.source_bit_depth = Some(16);
    engine.stage_chunk(&bytes, forged, 0, bytes.len()).unwrap();
    let sample = serde_json::from_value(json!({
        "id":"smp_forged", "assetUri":"forged.wav", "sha256":info.sha256, "format":"wav",
        "sampleRate":48000, "frames":"2", "channels":2,
    }))
    .unwrap();
    let asset = &engine.assets[&info.sha256];
    let key = CacheKey::new(&sample, 48000).unwrap();
    let result = asset.prepare(&engine.cache, &sample, key);
    assert!(matches!(result, Err(e) if e.code == codes::ASSET_UNAVAILABLE));
    assert!(engine
        .cache
        .get(&CacheKey::new(&sample, 48000).unwrap())
        .is_none());
    engine
        .store_sample(bytes.as_slice().into(), SampleFormat::Wav)
        .unwrap();
    assert_eq!(engine.assets[&info.sha256].info, info);
}

#[test]
fn iso_aliases_do_not_relax_other_container_or_pcm_checks() {
    let bytes = wav();
    let mut engine = Engine::new().unwrap();
    let mut info = inspected(&bytes);
    info.format = SampleFormat::M4a;
    engine
        .stage_chunk(&bytes, info.clone(), 0, bytes.len())
        .unwrap();
    let reference = |format: &str| {
        serde_json::from_value(json!({
            "id":"smp_alias", "assetUri":"alias.mp4", "sha256":info.sha256, "format":format,
            "sampleRate":48000, "frames":"2", "channels":2,
        }))
        .unwrap()
    };
    let asset = &engine.assets[&info.sha256];
    asset.validate(&reference("mp4")).unwrap();
    assert!(asset.validate(&reference("aac")).is_err());
    // Even a matching container alias cannot publish these disguised WAV bytes.
    let sample = reference("mp4");
    let key = CacheKey::new(&sample, 48000).unwrap();
    assert!(asset.prepare(&engine.cache, &sample, key).is_err());
    let mut other = info.clone();
    other.format = SampleFormat::Mp4;
    engine.stage_chunk(&bytes, other, 0, bytes.len()).unwrap();
    let asset = &engine.assets[&info.sha256];
    asset.validate(&reference("m4a")).unwrap();
    assert!(asset.validate(&reference("wav")).is_err());
}
