//! Verifies bit-exact audio parity for looped samples (`OxiResourceViewV1.loop_start/loop_end`)
//! across the C ABI 1.0 boundary using `oxitone.sampler` exported via `export_singleton_entry`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use oxitone::wire::{
    AllowPlugins, ChannelSpec, InstrumentRef, NoteSpec, PatternClipSpec, PatternSpec, SampleFormat,
    SampleRef, TempoSegment, TimeSignatureSegment, TrackSpec,
};
use oxitone::{
    AudioBackend, Beat, Engine, EngineOptions, PluginFormat, ProjectSnapshot, RenderOptions,
    PROTOCOL_VERSION,
};
use oxitone_graph::abi_export::export_singleton_entry;
use oxitone_oxp::sha256_hex;

fn build_looped_wav(frames: usize, loop_start: u32, loop_end: u32) -> Vec<u8> {
    let mut pcm = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let t = i as f32 / 48_000.0;
        let sample = (std::f32::consts::TAU * 220.0 * t).sin() * 0.6;
        let q = (sample * i16::MAX as f32).round() as i16;
        pcm.extend_from_slice(&q.to_le_bytes());
    }
    let data_size = pcm.len() as u32;
    let mut smpl = Vec::with_capacity(60);
    for word in [0u32, 0, 20_833, 60, 0, 0, 0, 1, 0] {
        smpl.extend_from_slice(&word.to_le_bytes());
    }
    for word in [0u32, 0, loop_start, loop_end - 1, 0, 0] {
        smpl.extend_from_slice(&word.to_le_bytes());
    }
    let smpl_size = smpl.len() as u32;
    let riff_size = 4 + (8 + 16) + (8 + data_size) + (8 + smpl_size);

    let mut out = Vec::with_capacity((riff_size + 8) as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&48_000u32.to_le_bytes());
    out.extend_from_slice(&(48_000u32 * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&pcm);
    out.extend_from_slice(b"smpl");
    out.extend_from_slice(&smpl_size.to_le_bytes());
    out.extend_from_slice(&smpl);
    out
}

#[test]
fn sampler_loop_points_match_bitwise_across_c_abi_v1() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp/oxp-loop-parity")
        .join(format!("pid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Short 4800-frame (0.1s) sample with loop [1200, 3600), held for 2 beats (1.0s at 120 BPM).
    let wav_bytes = build_looped_wav(4800, 1200, 3600);
    let wav_sha = sha256_hex(&wav_bytes);
    let wav_path = dir.join("looped.wav");
    std::fs::write(&wav_path, &wav_bytes).unwrap();

    let beat = |n, d| Beat::new(n, d).unwrap();
    let snap = ProjectSnapshot {
        protocol_version: PROTOCOL_VERSION.to_string(),
        revision: 1,
        id: "prj_loop_parity".into(),
        name: None,
        sample_rate: 48_000,
        block_size: 128,
        seed: 7,
        tempo_map: vec![TempoSegment {
            start_beat: Beat::ZERO,
            bpm: 120.0,
            curve: None,
        }],
        time_signature_map: vec![TimeSignatureSegment {
            start_bar: 1,
            numerator: 4,
            denominator: 4,
        }],
        markers: vec![],
        tracks: vec![TrackSpec {
            id: "trk_1".into(),
            name: None,
            channel_ids: vec!["chn_1".into()],
            tempo: None,
            pattern_clip_ids: vec!["pcl_1".into()],
            sample_clip_ids: vec![],
            enabled: None,
            mute: None,
            solo: None,
            midi_channel: None,
        }],
        channels: vec![ChannelSpec {
            id: "chn_1".into(),
            name: None,
            instrument: InstrumentRef {
                plugin_id: "oxitone.sampler".into(),
                plugin_version: "1.0.0".into(),
                instance_id: None,
                parameters: BTreeMap::from([("loop".into(), 1.0)]),
                resources: Some(BTreeMap::from([("sample".into(), "smp_loop".into())])),
                state: None,
            },
            effect_chain: vec![],
            level: 0.9,
            pan: 0.0,
            mute: None,
            solo: None,
            mixer_channel_id: "mix_master".into(),
            swing: None,
            output_routes: None,
            midi_routes: None,
        }],
        patterns: vec![PatternSpec {
            id: "pat_1".into(),
            name: None,
            length_beats: beat(2, 1),
            notes: vec![NoteSpec {
                id: None,
                pitch: 60,
                start: Beat::ZERO,
                duration: beat(2, 1),
                velocity: 0.9,
                off_velocity: None,
                chance: None,
                voice: None,
                tags: None,
                origin_key: None,
            }],
            parts: None,
        }],
        pattern_clips: vec![PatternClipSpec {
            id: "pcl_1".into(),
            track_id: "trk_1".into(),
            pattern_id: "pat_1".into(),
            start_beat: Beat::ZERO,
            duration_beats: Some(beat(2, 1)),
            source_offset_beats: None,
            loop_count: None,
            last_beat: None,
            transpose: None,
            velocity_scale: None,
            probability: None,
            source_seed: None,
            enabled: None,
        }],
        sample_clips: vec![],
        samples: vec![SampleRef {
            id: "smp_loop".into(),
            asset_uri: "looped.wav".into(),
            sha256: wav_sha,
            format: SampleFormat::Wav,
            channels: 1,
            sample_rate: 48_000,
            frames: 4800,
            edits: None,
            musical_length_beats: None,
            provenance: None,
        }],
        mixer_channels: vec![],
        automation: vec![],
        automation_clips: None,
    };

    let embedded = Engine::new(Some(EngineOptions {
        audio_backend: Some(AudioBackend::Simulated),
        allow_plugins: Some(AllowPlugins::Any),
        load_builtins: Some(true),
        ..Default::default()
    }))
    .unwrap();
    let emb_wav = dir.join("embedded.wav");
    let mut opts = RenderOptions::new(&emb_wav);
    opts.master_limiter = false;
    opts.tail_seconds = Some(0.0);
    embedded.render_wav(&snap, &opts, Some(&dir)).unwrap();

    let mut decoupled = Engine::new(Some(EngineOptions {
        audio_backend: Some(AudioBackend::Simulated),
        allow_plugins: Some(AllowPlugins::Any),
        load_builtins: Some(false),
        ..Default::default()
    }))
    .unwrap();
    let sampler = oxitone_instruments::plugin_by_id("oxitone.sampler").unwrap();
    let mut manifest = sampler.descriptor().to_manifest(env!("CARGO_PKG_VERSION"));
    // Simulate a plugin-only patch without changing the engine's embedded descriptor.
    manifest.plugin_version = "1.0.7".into();
    let mut standalone = snap;
    standalone.channels[0]
        .instrument
        .plugin_version
        .clone_from(&manifest.plugin_version);
    let entry = export_singleton_entry(
        || oxitone_instruments::plugin_by_id("oxitone.sampler").unwrap(),
        env!("CARGO_PKG_VERSION"),
        &manifest.plugin_version,
    );
    unsafe {
        decoupled
            .register_c_entry(entry, &manifest, "b".repeat(64))
            .unwrap();
    }
    assert_eq!(
        decoupled
            .plugin_info("oxitone.sampler", &manifest.plugin_version)
            .unwrap()
            .format,
        PluginFormat::Oxi
    );
    let dec_wav = dir.join("decoupled.wav");
    let mut dec_opts = RenderOptions::new(&dec_wav);
    dec_opts.master_limiter = false;
    dec_opts.tail_seconds = Some(0.0);
    decoupled
        .render_wav(&standalone, &dec_opts, Some(&dir))
        .unwrap();

    let emb_bytes = std::fs::read(&emb_wav).unwrap();
    let dec_bytes = std::fs::read(&dec_wav).unwrap();
    assert_eq!(
        emb_bytes, dec_bytes,
        "looped sample over C ABI 1.0 must match embedded oxitone.sampler bitwise"
    );

    let samples: Vec<f32> = dec_bytes[44..]
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    let tail_peak = samples[48_000..]
        .iter()
        .map(|s| s.abs())
        .fold(0.0_f32, f32::max);
    assert!(
        tail_peak > 0.1,
        "expected looped audio past 0.5s, got tail_peak={tail_peak}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
