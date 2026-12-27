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
fn counts_stereo_trim_and_decode_workspace_at_the_target_clock() {
    let cache = SampleCache::new();
    let temporary = (44_100 + 22_050) * 8;
    let room = 24_000 * 8 + temporary;
    let live = WASM_MEMORY_BYTES as usize - room;
    let mut budget = SampleBudget::new(live);
    budget.include(&cache, &sample(), 2, 48_000).unwrap();
    assert_eq!(budget.resident, (live + 24_000 * 8) as u128);
    assert!(SampleBudget::new(live + 1)
        .include(&cache, &sample(), 2, 48_000)
        .is_err());
    assert!(SampleBudget::new(live)
        .include(&cache, &sample(), 2, 96_000)
        .is_err());
}

#[test]
fn exact_duplicates_share_one_segment_but_distinct_edits_accumulate() {
    let cache = SampleCache::new();
    let mut first = sample();
    let mut budget = SampleBudget::new(0);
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
    let mut budget = SampleBudget::new(0);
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
    SampleBudget::new(live)
        .include(&cache, &sample(), 8, 48_000)
        .unwrap();
    assert!(SampleBudget::new(live + 1)
        .include(&cache, &sample(), 8, 48_000)
        .is_err());
    SampleBudget::new(live + 1)
        .include(&cache, &sample(), 2, 48_000)
        .unwrap();
}

#[test]
fn same_rate_edits_become_the_prepared_planes_without_another_copy() {
    let cache = SampleCache::new();
    let mut item = sample();
    let live = WASM_MEMORY_BYTES as usize - (44_100 + 22_050) * 8;
    SampleBudget::new(live)
        .include(&cache, &item, 2, 44_100)
        .unwrap();
    assert!(SampleBudget::new(live + 1)
        .include(&cache, &item, 2, 44_100)
        .is_err());

    // A 256 MiB stereo float file can fit alongside its decoded and prepared PCM.
    item.frames = 256 * 1024 * 1024 / 8;
    item.edits = None;
    let mut budget = SampleBudget::new(256 * 1024 * 1024 + 44);
    budget.include(&cache, &item, 2, 44_100).unwrap();
    assert_eq!(budget.resident, 512 * 1024 * 1024 + 44);
}
