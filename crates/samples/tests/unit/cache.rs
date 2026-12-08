use super::*;
use crate::fixtures::{build_wav, sample_ref_for, sine_interleaved};
use oxitone_core::wire::{SampleEditSpec, SampleFormat};

fn decoded_fixture() -> (Vec<u8>, DecodedSample) {
    let bytes = build_wav(
        1,
        44100,
        16,
        false,
        &sine_interleaved(256, 1, 44100, 440.0),
        None,
    );
    let decoded = crate::decode_bytes(&bytes, SampleFormat::Wav).unwrap();
    (bytes, decoded)
}

#[test]
fn key_changes_with_edit_spec() {
    let (bytes, _) = decoded_fixture();
    let plain = sample_ref_for(&bytes, SampleFormat::Wav, 44100, 1, 256);
    let mut trimmed = plain.clone();
    trimmed.edits = Some(SampleEditSpec {
        start_frame: Some(10),
        ..Default::default()
    });
    let a = CacheKey::new(&plain, 48000).unwrap();
    let b = CacheKey::new(&trimmed, 48000).unwrap();
    let c = CacheKey::new(&plain, 44100).unwrap();
    assert_ne!(a, b);
    assert_ne!(a, c);
    assert_eq!(a, CacheKey::new(&plain, 48000).unwrap());
}

#[test]
fn prepare_cached_returns_shared_arc() {
    let (bytes, decoded) = decoded_fixture();
    let reference = sample_ref_for(&bytes, SampleFormat::Wav, 44100, 1, 256);
    let cache = SampleCache::new();
    assert!(cache.is_empty());
    let first = prepare_cached(&cache, &reference, &decoded, 44100).unwrap();
    let second = prepare_cached(&cache, &reference, &decoded, 44100).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(cache.len(), 1);
    cache.clear();
    assert!(cache.is_empty());
}

#[test]
fn file_verification_detects_missing_and_modified_assets() {
    let dir = std::env::temp_dir().join(format!("oxitone-sample-cache-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("tone.wav");
    let (bytes, _) = decoded_fixture();
    std::fs::write(&path, &bytes).unwrap();
    let sha = crate::sha256_hex(&bytes);
    let cache = SampleCache::new();
    assert!(!cache.is_file_verified(&path, &sha).unwrap());
    cache.record_file_verified(path.clone(), &sha);
    assert!(cache.is_file_verified(&path, &sha).unwrap());
    assert!(!cache.is_file_verified(&path, &"00".repeat(32)).unwrap());
    // Changing file length invalidates the verified stamp immediately.
    let mut altered = bytes.clone();
    altered.push(0);
    std::fs::write(&path, &altered).unwrap();
    assert!(!cache.is_file_verified(&path, &sha).unwrap());
    std::fs::remove_file(&path).unwrap();
    assert!(cache.is_file_verified(&path, &sha).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
