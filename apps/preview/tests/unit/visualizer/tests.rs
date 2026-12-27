use crate::engine::preview_source::{audio_key, validate_ui_refresh};
use crate::plugin::catalog::PluginInfo;
use crate::plugin::details::{DetailTarget, PluginDetails};
use crate::plugin::layout::builtin::panel;
use crate::plugin::layout::validation::validate;
use crate::visualizer::{
    fft::{hz_to_note, FftScratch},
    loudness::LoudnessState,
    oscilloscope::find_rising_trigger,
    spectrum::SpectrumState,
    vectorscope::VectorscopeState,
    Params,
};
use oxitone_core::beat::Beat;
use oxitone_core::wire::{
    ChannelSpec, EffectRef, InstrumentRef, ProjectSnapshot, TempoSegment, TimeSignatureSegment,
};
use oxitone_core::PROTOCOL_VERSION;
use oxitone_mixer::VISUALIZER_PLUGIN_IDS;
use oxitone_render::builtin_registry;
use std::collections::{BTreeMap, VecDeque};

fn minimal_snapshot_with_spectrum(
    params: BTreeMap<String, f64>,
    mix: Option<f64>,
    bypass: Option<bool>,
) -> ProjectSnapshot {
    ProjectSnapshot {
        protocol_version: PROTOCOL_VERSION.to_string(),
        revision: 1,
        id: "prj_vis".into(),
        name: None,
        sample_rate: 48_000,
        block_size: 128,
        seed: 1,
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
        tracks: vec![],
        patterns: vec![],
        pattern_clips: vec![],
        sample_clips: vec![],
        samples: vec![],
        channels: vec![ChannelSpec {
            id: "chn_1".into(),
            name: None,
            instrument: InstrumentRef {
                instance_id: None,
                plugin_id: "oxitone.wavetable".into(),
                plugin_version: "1.0.0".into(),
                parameters: BTreeMap::new(),
                resources: None,
                state: None,
            },
            effect_chain: vec![EffectRef {
                instance_id: Some("vis_1".into()),
                plugin_id: "oxitone.spectrum".into(),
                plugin_version: "1.0.0".into(),
                parameters: params,
                resources: None,
                state: None,
                bypass,
                mix,
            }],
            level: 1.0,
            pan: 0.0,
            swing: None,
            mixer_channel_id: "mix_master".into(),
            output_routes: None,
            midi_routes: None,
            mute: None,
            solo: None,
        }],
        mixer_channels: vec![],
        automation: vec![],
        automation_clips: None,
    }
}

#[test]
fn all_five_visualizer_layouts_validate_cleanly() {
    let registry = builtin_registry().unwrap();
    for id in VISUALIZER_PLUGIN_IDS {
        let descriptor = registry
            .lookup_descriptor(id, "1.0.0")
            .expect("missing visualizer descriptor")
            .clone();
        let details = PluginDetails {
            target: DetailTarget::ChannelInsert("chn_1".into(), 0),
            owner_name: "Channel 1".into(),
            name: id.into(),
            info: PluginInfo {
                descriptor: descriptor.clone(),
                library: None,
                instances: BTreeMap::new(),
            },
            parameters: vec![],
            settings: vec![],
            resources: vec![],
            state: None,
            source: serde_json::Value::Null,
        };
        let layout = panel(&details);
        assert_eq!(layout.size.width, 920);
        // The nameplate and case add 36 px to the 660 px panel.
        assert_eq!(layout.size.height, 696);
        if id == "oxitone.spectrogram" {
            let display = &layout.pages[0].groups[1];
            // Keep Freeze on the same row as the two knobs below the full-width picker.
            assert_eq!(display.columns, 3);
            assert_eq!(display.controls[0].bindings(), ["palette"]);
        }
        validate(&layout, &descriptor).unwrap_or_else(|e| panic!("{id}: {e}"));
    }
}

#[test]
fn fft_and_spectrum_find_440_hz_sine_peak_and_note() {
    assert_eq!(hz_to_note(440.0), "A4 +0c");
    let mut fft = FftScratch::default();
    let mut state = SpectrumState::default();
    let mut interleaved = Vec::with_capacity(4096 * 2);
    for i in 0..4096 {
        let s = (std::f64::consts::TAU * 440.0 * i as f64 / 48_000.0).sin() as f32;
        interleaved.push(s);
        interleaved.push(s);
    }
    let map = BTreeMap::from([("resolution".into(), 2.0), ("smoothing".into(), 0.0)]);
    state.push(&interleaved, 48_000.0, &mut fft, &Params::Map(Some(&map)));
    let mut peak = None;
    for chunk in [&interleaved[..]] {
        let _ = chunk;
    }
    fft.compute_db(
        &interleaved
            .chunks_exact(2)
            .map(|c| c[0])
            .collect::<Vec<_>>(),
        4096,
    );
    if let Some((hz, db)) = crate::visualizer::fft::dominant_peak(&fft.raw_db, 48_000.0, 4096) {
        peak = Some((hz, db));
    }
    let (hz, db) = peak.expect("expected 440 Hz peak");
    assert!((hz - 440.0).abs() < 3.0, "got {hz} Hz");
    assert!(db > -2.0 && db < 0.5, "got {db} dB");
}

#[test]
fn loudness_state_measures_bs1770_and_resets() {
    let mut loudness = LoudnessState::new(48_000);
    let amp = 10.0_f64.powf(-6.0 / 20.0);
    let mut stereo = Vec::with_capacity(153_600 * 2);
    for i in 0..153_600 {
        let s = (amp * (std::f64::consts::TAU * 1000.0 * i as f64 / 48_000.0).sin()) as f32;
        stereo.push(s);
        stereo.push(s);
    }
    for block in stereo.chunks(256 * 2) {
        loudness.push(block, 48_000);
    }
    let (m, s, i, tp, crest) = loudness.metrics();
    assert!((-8.0..-4.0).contains(&m), "momentary={m}");
    assert!((-8.0..-4.0).contains(&s), "short_term={s}");
    assert!((i + 6.).abs() < 0.02, "integrated={i}");
    assert!((-6.5..-5.5).contains(&tp), "true_peak={tp}");
    assert!((crest - 3.01).abs() < 0.6, "crest={crest}");
    loudness.reset();
    let (m2, s2, i2, tp2, _) = loudness.metrics();
    assert!(!m2.is_finite() && !s2.is_finite() && !i2.is_finite() && !tp2.is_finite());
}

#[test]
fn vectorscope_and_oscilloscope_analyze_stereo_and_trigger() {
    let mut vec_state = VectorscopeState::default();
    let mono: Vec<f32> = (0..256)
        .flat_map(|i| {
            let s = ((i as f32) * 0.1).sin();
            [s, s]
        })
        .collect();
    for _ in 0..16 {
        vec_state.push(&mono);
    }
    assert!(vec_state.correlation > 0.98);
    assert!(vec_state.width_pct < 2.0);
    assert!(vec_state.balance_db.abs() < 0.2);

    let mut anti = VectorscopeState::default();
    let inv: Vec<f32> = (0..256)
        .flat_map(|i| {
            let s = ((i as f32) * 0.1).sin();
            [s, -s]
        })
        .collect();
    for _ in 0..16 {
        anti.push(&inv);
    }
    assert!(anti.correlation < -0.98);
    assert!(anti.width_pct > 98.0);

    let mut ring = VecDeque::new();
    for i in 0..2048 {
        let s = (std::f64::consts::TAU * 100.0 * i as f64 / 48_000.0).sin() as f32;
        ring.push_back([s, s]);
    }
    let idx = find_rising_trigger(&ring, 512, 0.0, 0).expect("missing trigger");
    assert!(ring[idx - 1][0] <= -0.02 || ring[idx][0] >= 0.0);
}

#[test]
fn visualizer_ui_edits_keep_audio_key_invariant_and_validate_bounds() {
    let registry = builtin_registry().unwrap();
    let snap_a = minimal_snapshot_with_spectrum(
        BTreeMap::from([("floorDb".into(), -90.0), ("peakHold".into(), 1.0)]),
        Some(1.0),
        Some(false),
    );
    let snap_b = minimal_snapshot_with_spectrum(
        BTreeMap::from([("floorDb".into(), -60.0), ("freeze".into(), 1.0)]),
        Some(0.2),
        Some(true),
    );
    let k_a = audio_key(&snap_a, "", &[], &[], &[], None, None).unwrap();
    let k_b = audio_key(&snap_b, "", &[], &[], &[], None, None).unwrap();
    assert_eq!(k_a, k_b);
    assert!(validate_ui_refresh(&snap_b, &registry).is_ok());

    let invalid =
        minimal_snapshot_with_spectrum(BTreeMap::from([("floorDb".into(), 10.0)]), None, None);
    assert!(validate_ui_refresh(&invalid, &registry).is_err());

    let unknown =
        minimal_snapshot_with_spectrum(BTreeMap::from([("notAParam".into(), 0.0)]), None, None);
    assert!(validate_ui_refresh(&unknown, &registry).is_err());
}
