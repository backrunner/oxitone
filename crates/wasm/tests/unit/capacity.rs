use super::*;
use serde_json::json;

fn sample() -> SampleRef {
    serde_json::from_value(json!({
        "id": "smp_budget",
        "assetUri": "probe.wav",
        "sha256": "ab".repeat(32),
        "format": "wav",
        "sampleRate": 44100,
        "frames": "44100",
        "channels": 2,
        "edits": {"startFrame": "4410", "endFrame": "26460"}
    }))
    .unwrap()
}

#[test]
fn alternate_tiers_only_need_extra_memory_for_rate_converted_samples() {
    let cache = SampleCache::new();
    let item = sample();
    for rate in [44_100, 48_000] {
        cache.insert(
            CacheKey::new(&item, rate).unwrap(),
            oxitone_samples::PreparedSample::from_pcm(vec![vec![0.0]], rate),
        );
    }
    let full = WASM_MEMORY_BYTES as usize;
    let mut standard = SampleBudget::new(full, ResampleQuality::Sinc256);
    standard.include(&cache, &item, 2, 48_000).unwrap();
    for quality in [ResampleQuality::Sinc64, ResampleQuality::Sinc512] {
        let mut budget = SampleBudget::new(full, quality);
        let shared = budget.include(&cache, &item, 2, 44_100).unwrap();
        assert_eq!(shared, CacheKey::new(&item, 44_100).unwrap());
        assert!(budget.include(&cache, &item, 2, 48_000).is_err());
        let mut budget = SampleBudget::new(0, quality);
        let key = budget.include(&cache, &item, 2, 48_000).unwrap();
        assert_eq!(key.resample_quality, quality);
        assert_eq!(budget.include(&cache, &item, 2, 48_000).unwrap(), key);
        assert_eq!(budget.resident, 24_000 * 8);
    }
}

#[cfg(feature = "wav-export")]
#[test]
fn exporting_each_tier_keeps_only_the_live_conversion_cached() {
    use oxitone_core::wire::{BitDepth, Dither, SampleFormat};
    use std::borrow::Cow;
    use std::sync::Arc;

    let mut snapshot: ProjectSnapshot = serde_json::from_value(json!({
        "protocolVersion": oxitone_core::version::PROTOCOL_VERSION,
        "revision":"1", "id":"prj_cache", "sampleRate":44100, "blockSize":128, "seed":7,
        "tempoMap":[{"startBeat":{"numerator":0, "denominator":1}, "bpm":120}],
        "timeSignatureMap":[{"startBar":1, "numerator":4, "denominator":4}],
        "markers":[], "tracks":[], "patterns":[], "patternClips":[], "sampleClips":[],
        "samples":[], "channels":[], "mixerChannels":[], "automation":[]
    }))
    .unwrap();
    let mut engine = Engine::new().unwrap();
    engine.compile(snapshot.clone()).unwrap();
    let render = |engine: &mut Engine, quality| {
        engine
            .wav(128, 0, BitDepth::Float32, Dither::None, quality)
            .unwrap();
    };
    render(&mut engine, ResampleQuality::default());
    let bytes = std::mem::take(&mut engine.binary);
    let info = engine
        .store_sample(Cow::Owned(bytes), SampleFormat::Wav)
        .unwrap();
    let source = SampleRef {
        sha256: info["sha256"].as_str().unwrap().to_owned(),
        frames: 128,
        edits: None,
        ..sample()
    };
    snapshot.sample_rate = 48_000;
    let key = CacheKey::new(&source, snapshot.sample_rate).unwrap();
    snapshot.samples.push(source);
    engine.compile(snapshot).unwrap();
    let live = engine.cache.get(&key).unwrap();
    for tier in [
        ResampleQuality::Sinc512,
        ResampleQuality::Sinc64,
        ResampleQuality::Sinc256,
    ] {
        render(&mut engine, tier);
        assert_eq!(engine.cache.len(), 1);
        assert!(Arc::ptr_eq(&live, &engine.cache.get(&key).unwrap()));
    }
}

#[test]
fn counts_stereo_trim_and_decode_workspace_at_the_target_clock() {
    let cache = SampleCache::new();
    let temporary = (44_100 + 22_050) * 8;
    let room = 24_000 * 8 + temporary;
    let live = WASM_MEMORY_BYTES as usize - room;
    let mut budget = SampleBudget::new(live, ResampleQuality::default());
    budget.include(&cache, &sample(), 2, 48_000).unwrap();
    assert_eq!(budget.resident, (live + 24_000 * 8) as u128);
    assert!(SampleBudget::new(live + 1, ResampleQuality::default())
        .include(&cache, &sample(), 2, 48_000)
        .is_err());
    assert!(SampleBudget::new(live, ResampleQuality::default())
        .include(&cache, &sample(), 2, 96_000)
        .is_err());
}

#[test]
fn exact_duplicates_share_one_segment_but_distinct_edits_accumulate() {
    let cache = SampleCache::new();
    let mut first = sample();
    let mut budget = SampleBudget::new(0, ResampleQuality::default());
    budget.include(&cache, &first, 2, 48_000).unwrap();
    budget.include(&cache, &first, 2, 48_000).unwrap();
    assert_eq!(budget.resident, 24_000 * 8);
    first.edits.as_mut().unwrap().start_frame = Some(0);
    budget.include(&cache, &first, 2, 48_000).unwrap();
    assert_eq!(budget.resident, (24_000 + 28_800) * 8);
    first.edits.as_mut().unwrap().end_frame = Some(0);
    assert!(budget.include(&cache, &first, 2, 48_000).is_err());
}

#[test]
fn one_frame_survives_rounding_and_unrepresentable_lengths_fail() {
    let cache = SampleCache::new();
    let mut budget = SampleBudget::new(0, ResampleQuality::default());
    let mut item = sample();
    item.frames = 1;
    item.channels = 1;
    item.edits = None;
    budget.include(&cache, &item, 1, 8_000).unwrap();
    assert_eq!(budget.resident, 4);
    item.frames = u64::MAX;
    assert!(budget.include(&cache, &item, 1, 192_000).is_err());
}

#[test]
fn original_multichannel_planes_coexist_with_the_stereo_downmix() {
    let cache = SampleCache::new();
    let room = 44_100 * (8 + 2) * size_of::<f32>();
    let live = WASM_MEMORY_BYTES as usize - room;
    SampleBudget::new(live, ResampleQuality::default())
        .include(&cache, &sample(), 8, 48_000)
        .unwrap();
    assert!(SampleBudget::new(live + 1, ResampleQuality::default())
        .include(&cache, &sample(), 8, 48_000)
        .is_err());
    SampleBudget::new(live + 1, ResampleQuality::default())
        .include(&cache, &sample(), 2, 48_000)
        .unwrap();
}

#[test]
fn same_rate_edits_become_the_prepared_planes_without_another_copy() {
    let cache = SampleCache::new();
    let mut item = sample();
    let live = WASM_MEMORY_BYTES as usize - (44_100 + 22_050) * 8;
    SampleBudget::new(live, ResampleQuality::default())
        .include(&cache, &item, 2, 44_100)
        .unwrap();
    assert!(SampleBudget::new(live + 1, ResampleQuality::default())
        .include(&cache, &item, 2, 44_100)
        .is_err());

    // A 256 MiB stereo float file can fit alongside its decoded and prepared PCM.
    item.frames = 256 * 1024 * 1024 / 8;
    item.edits = None;
    let mut budget = SampleBudget::new(256 * 1024 * 1024 + 44, ResampleQuality::default());
    budget.include(&cache, &item, 2, 44_100).unwrap();
    assert_eq!(budget.resident, 512 * 1024 * 1024 + 44);
}
