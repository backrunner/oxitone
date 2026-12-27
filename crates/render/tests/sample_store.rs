//! Graph rebuilds must bind the correct source, musical length and PCM rate.
mod common;

use common::{base_snapshot, beat, out_dir, sample_asset};
use oxitone_core::wire::{ResampleQuality, SampleEditSpec};
use oxitone_render::{builtin_registry, RenderGraph, RenderGraphOptions, SampleStore};
use oxitone_samples::{PreparedSample, SampleCache};
use std::sync::Arc;

#[test]
fn a_reused_store_reprepares_for_each_graph_rate_edits_and_quality() {
    let dir = out_dir("sample-store-rebind");
    let mut song = base_snapshot();
    song.samples
        .push(sample_asset(&dir, "smp_source", &[0.25; 480], (1, 1)));
    let store = SampleStore::new(None);
    let registry = builtin_registry().unwrap();
    let mut options = RenderGraphOptions::default();
    options.compile.resample_quality = Some(ResampleQuality::Sinc512);
    let compile = |song: &oxitone_core::wire::ProjectSnapshot, options: &RenderGraphOptions| {
        RenderGraph::compile(song, &registry, &store, options).unwrap();
        store.get_prepared("smp_source").unwrap()
    };
    let first = compile(&song, &options);
    assert_eq!(first.frames(), 480);
    options.compile.sample_rate = Some(96_000);
    let second = compile(&song, &options);
    assert_eq!((second.sample_rate, second.frames()), (96_000, 960));
    assert_eq!(first.sample_rate, 48_000);
    song.samples[0].edits = Some(SampleEditSpec {
        start_frame: Some(48),
        ..Default::default()
    });
    assert_eq!(compile(&song, &options).frames(), 864);
    options.compile.resample_quality = None;
    compile(&song, &options);
    assert_eq!(store.resample_quality(), ResampleQuality::Sinc256);
    let previous = song.samples.pop().unwrap();
    song.samples
        .push(sample_asset(&dir, "smp_source", &[-0.25; 480], (1, 1)));
    assert_ne!(previous.sha256, song.samples[0].sha256);
    assert!(compile(&song, &options).channels[0][400] < 0.);
    song.samples.clear();
    store.prepare_all(&song, 96_000).unwrap();
    assert!(store.get_prepared("smp_source").is_none());
}

#[test]
fn same_asset_can_have_two_tempo_interpretations() {
    let mut song = base_snapshot();
    let sample = sample_asset(&out_dir("sample-store-length"), "a", &[0.25; 64], (1, 1));
    let mut other = sample.clone();
    other.id = "b".into();
    other.musical_length_beats = Some(beat(2, 1));
    song.samples = vec![sample, other];
    let store = SampleStore::new(None);
    store.prepare_all(&song, 48_000).unwrap();
    assert_eq!(
        store.get_prepared("a").unwrap().musical_length_beats,
        Some(beat(1, 1))
    );
    assert_eq!(
        store.get_prepared("b").unwrap().musical_length_beats,
        Some(beat(2, 1))
    );
}

#[test]
fn mismatched_file_dimensions_fail_on_cold_and_cached_loads() {
    let mut song = base_snapshot();
    song.samples.push(sample_asset(
        &out_dir("sample-store-dims"),
        "a",
        &[0.125; 128],
        (1, 1),
    ));
    let cache = Arc::new(SampleCache::new());
    let new_store = || SampleStore::with_shared_cache(None, cache.clone());
    for _ in 0..2 {
        for field in ["sampleRate", "frames", "channels", "format"] {
            let mut bad = song.clone();
            let sample = &mut bad.samples[0];
            match field {
                "sampleRate" => sample.sample_rate = 44_100,
                "frames" => sample.frames += 1,
                "channels" => sample.channels = 2,
                _ => sample.format = oxitone_core::wire::SampleFormat::Aiff,
            }
            assert!(new_store().prepare_all(&bad, 48_000).is_err(), "{field}");
        }
        new_store().prepare_all(&song, 48_000).unwrap();
    }
}

#[test]
fn injected_pcm_cannot_be_relabelled_as_a_different_sample_rate() {
    let mut song = base_snapshot();
    song.samples.push(sample_asset(
        &out_dir("sample-store-injected"),
        "a",
        &[0.; 48],
        (1, 1),
    ));
    let pcm = Arc::new(PreparedSample::from_pcm(vec![vec![0.; 48]], 48_000));
    let store = SampleStore::from_prepared(vec![("a".into(), pcm.clone())], 48_000);
    store.prepare_all(&song, 48_000).unwrap();
    assert!(store.prepare_all(&song, 96_000).is_err());
    store.prepare_all(&song, 48_000).unwrap();
    assert!(Arc::ptr_eq(&store.get_prepared("a").unwrap(), &pcm));
}
