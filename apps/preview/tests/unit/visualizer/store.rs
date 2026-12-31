use super::*;
use crate::visualizer::{spectrogram::COLUMNS, tests::minimal_snapshot_with_spectrum};

fn stereo_tone() -> Vec<f32> {
    (0..4800)
        .flat_map(|i| {
            let phase = i as f32 * std::f32::consts::TAU / 48.;
            [phase.sin() * 0.2, phase.cos() * 0.2]
        })
        .collect()
}

#[test]
fn a_full_window_of_silence_does_not_qualify_as_a_signal() {
    let mut fft = FftScratch::default();
    let mut spectrum = SpectrumState::default();
    let mut osc = OscilloscopeState::default();
    let mut vectors = VectorscopeState::new(48_000);
    let mut spectrogram = SpectrogramState::default();
    let mut loudness = LoudnessState::new(48000);
    let silent = vec![0.; 9600];
    let p = Params::from_effect(None);
    spectrum.push(&silent, 48000., &mut fft, &p);
    osc.push(&silent, 48000.);
    vectors.push(&silent);
    for _ in 0..COLUMNS * 2 {
        spectrogram.push(&silent[..1920], 48000., &mut fft, &p);
        loudness.push(&silent, 48000);
    }
    for state in [
        AnalyzerState::Spectrum(spectrum),
        AnalyzerState::Oscilloscope(osc),
        AnalyzerState::Vectorscope(vectors),
        AnalyzerState::Spectrogram(spectrogram),
        AnalyzerState::Loudness(Box::new(loudness)),
    ] {
        assert!(!state.ready_for_capture());
    }
}

#[test]
fn rolling_displays_need_the_entire_visible_history() {
    let samples = stereo_tone();
    let mut fft = FftScratch::default();
    let mut spectrogram = AnalyzerState::Spectrogram(SpectrogramState::default());
    let mut loudness = AnalyzerState::Loudness(Box::new(LoudnessState::new(48000)));
    for tick in 1..=COLUMNS * 2 {
        if let AnalyzerState::Spectrogram(s) = &mut spectrogram {
            s.push(
                &samples[..1920],
                48000.,
                &mut fft,
                &Params::from_effect(None),
            );
        }
        assert_eq!(spectrogram.ready_for_capture(), tick == COLUMNS * 2);
    }
    for hop in 1..=81 {
        if let AnalyzerState::Loudness(s) = &mut loudness {
            s.push(&samples, 48000);
        }
        // Short-term measurement first exists at 3 s. We need 50 such hops on screen.
        assert_eq!(loudness.ready_for_capture(), hop >= 79);
    }
}

fn tap(slot: usize, plugin: &str, id: Option<&str>) -> InsertTapNode {
    InsertTapNode {
        plugin_id: plugin.into(),
        instance_id: id.map(str::to_owned),
        slot: InsertTapSlot::Channel {
            channel_id: "chn_1".into(),
            slot,
        },
        tap: std::sync::Arc::new(oxitone_mixer::tap::AudioTap::new(8192)),
    }
}

fn feed(node: &InsertTapNode) {
    let signal = stereo_tone();
    let left: Vec<f32> = signal.iter().step_by(2).copied().collect();
    let right: Vec<f32> = signal.iter().skip(1).step_by(2).copied().collect();
    node.tap.capture(&left, &right);
}

#[test]
fn history_follows_the_instance_but_never_a_new_type_or_sample_rate() {
    let mut store = VisualizerStore::default();
    let snapshot = minimal_snapshot_with_spectrum(Default::default(), None, None);
    let nodes = [tap(0, "oxitone.spectrum", Some("vis_1"))];
    store.attach(&nodes, 48_000);
    feed(&nodes[0]);
    store.update(&snapshot, &nodes, 1, true);
    let moved = [tap(1, "oxitone.spectrum", Some("vis_1"))];
    store.attach(&moved, 48_000);
    assert!(store.state("vis_1").unwrap().ready_for_capture());
    store.attach(&moved, 44_100);
    assert!(!store.state("vis_1").unwrap().ready_for_capture());
    store.attach(&[tap(1, "oxitone.oscilloscope", Some("vis_1"))], 44_100);
    assert!(matches!(
        store.state("vis_1"),
        Some(AnalyzerState::Oscilloscope(_))
    ));
    store.attach(&[tap(0, "oxitone.spectrum", None)], 44_100);
    assert!(store.state("vis_1").is_none());
    let key = crate::plugin::identity::legacy_key(&DetailTarget::ChannelInsert("chn_1".into(), 0));
    store.attach(&[tap(0, "oxitone.vectorscope", None)], 44_100);
    assert!(matches!(
        store.state(&key),
        Some(AnalyzerState::Vectorscope(_))
    ));
    store.attach(&[], 44_100);
    assert!(store.states.is_empty());
}

#[test]
fn scope_holds_while_idle_and_never_joins_disconnected_waveforms() {
    let mut store = VisualizerStore::default();
    let mut snapshot = minimal_snapshot_with_spectrum(Default::default(), None, None);
    let nodes = [tap(0, "oxitone.oscilloscope", Some("vis_1"))];
    store.attach(&nodes, 48_000);
    let wave = |store: &VisualizerStore| {
        let Some(AnalyzerState::Oscilloscope(s)) = store.state("vis_1") else {
            panic!()
        };
        s.window_slice(1, 200, 0., 0)
    };
    let input = &nodes[0].tap;
    for (playing, frozen, bypass) in [(false, 0., false), (true, 1., false), (true, 0., true)] {
        input.capture(&[1.; 128], &[1.; 128]);
        store.update(&snapshot, &nodes, 0, true);
        let saved = wave(&store);
        snapshot.channels[0].effect_chain[0]
            .parameters
            .insert("freeze".into(), frozen);
        input.set_bypass_override(Some(bypass));
        store.update(&snapshot, &nodes, 0, playing);
        assert_eq!(wave(&store), saved);
        snapshot.channels[0].effect_chain[0].parameters.clear();
        input.set_bypass_override(None);
        input.capture(&[-1.; 32], &[-1.; 32]);
        store.update(&snapshot, &nodes, 0, true);
        assert_eq!(wave(&store), [[-1.; 2]; 32]);
    }
    input.capture(&[0.; 16], &[0.; 16]);
    store.update(&snapshot, &nodes, 1, true);
    assert_eq!(wave(&store), [[0.; 2]; 16]);
    feed(&nodes[0]);
    feed(&nodes[0]);
    assert!(input.dropped() > 0);
    store.update(&snapshot, &nodes, 1, true);
    input.capture(&[0.; 32], &[0.; 32]);
    store.update(&snapshot, &nodes, 1, true);
    assert_eq!(wave(&store), [[0.; 2]; 32]);
}

#[test]
fn spectrum_and_waterfall_never_analyze_a_window_across_a_gap() {
    let mut store = VisualizerStore::default();
    let snapshot = minimal_snapshot_with_spectrum(Default::default(), None, None);
    let nodes = [
        tap(0, "oxitone.spectrum", Some("vis_1")),
        tap(1, "oxitone.spectrogram", Some("vis_2")),
    ];
    store.attach(&nodes, 48_000);
    for node in &nodes {
        node.tap.capture(&[1.; 1536], &[1.; 1536]);
    }
    store.update(&snapshot, &nodes, 0, true);
    store.update(&snapshot, &nodes, 0, false);
    for node in &nodes {
        node.tap.capture(&[0.; 1024], &[0.; 1024]);
    }
    store.update(&snapshot, &nodes, 0, true);
    assert!(!store.state("vis_1").unwrap().ready_for_capture());
    let Some(AnalyzerState::Spectrogram(s)) = store.state("vis_2") else {
        panic!()
    };
    assert!(s.columns.is_empty());
    nodes[1].tap.capture(&[0.; 1024], &[0.; 1024]);
    store.update(&snapshot, &nodes, 0, true);
    let Some(AnalyzerState::Spectrogram(s)) = store.state("vis_2") else {
        panic!()
    };
    assert!(s.columns[0].iter().all(|&v| v == -180.));
}

#[test]
fn frozen_tap_drains_without_being_invalidated_by_a_live_neighbor() {
    let mut store = VisualizerStore::default();
    let mut snapshot = minimal_snapshot_with_spectrum(Default::default(), None, None);
    let chain = &mut snapshot.channels[0].effect_chain;
    let mut live = chain[0].clone();
    live.plugin_id = "oxitone.loudness".into();
    live.instance_id = Some("vis_2".into());
    chain.push(live);
    chain[0].parameters.insert("freeze".into(), 1.);
    let nodes = [
        tap(0, "oxitone.spectrum", Some("vis_1")),
        tap(1, "oxitone.loudness", Some("vis_2")),
    ];
    store.attach(&nodes, 48_000);
    feed(&nodes[0]);
    feed(&nodes[1]);
    store.update(&snapshot, &nodes, 0, true);
    assert_eq!(store.tick("vis_1"), Some(0));
    assert_eq!(store.tick("vis_2"), Some(1));
    snapshot.channels[0].effect_chain[0].parameters.clear();
    store.update(&snapshot, &nodes, 0, true);
    assert_eq!(store.tick("vis_1"), Some(0));
    store.reset_loudness("vis_2");
    assert_eq!(store.tick("vis_2"), Some(2));
    feed(&nodes[0]);
    store.update(&snapshot, &nodes, 0, true);
    assert!(store.state("vis_1").unwrap().ready_for_capture());
    assert_eq!(store.tick("vis_1"), Some(1));
    assert_eq!(store.tick("vis_2"), Some(2));
}

#[test]
fn vectorscope_preserves_tap_pairing_and_excludes_paused_frozen_and_bypassed_audio() {
    let mut store = VisualizerStore::default();
    let mut snapshot = minimal_snapshot_with_spectrum(Default::default(), None, None);
    let id = "oxitone.vectorscope";
    snapshot.channels[0].effect_chain[0].plugin_id = id.into();
    let nodes = [tap(0, id, Some("vis_1"))];
    let input = &nodes[0].tap;
    store.attach(&nodes, snapshot.sample_rate);
    let trace = |store: &VisualizerStore| {
        let Some(AnalyzerState::Vectorscope(state)) = store.state("vis_1") else {
            panic!("missing vectorscope");
        };
        state.trail(1.).map(|(pair, _)| pair).collect::<Vec<_>>()
    };
    input.capture(&[0.1, 0.2], &[-0.1, -0.2]);
    store.update(&snapshot, &nodes, 0, true);
    let held = trace(&store);
    assert_eq!(held, [[0.2, -0.2], [0.1, -0.1]]);

    for (playing, freeze, bypass) in [(false, 0., false), (true, 1., false), (true, 0., true)] {
        snapshot.channels[0].effect_chain[0]
            .parameters
            .insert("freeze".into(), freeze);
        input.set_bypass_override(Some(bypass));
        feed(&nodes[0]);
        store.update(&snapshot, &nodes, 0, playing);
        assert_eq!(trace(&store), held);
        assert_eq!(store.tick("vis_1"), Some(1));
    }
    input.set_bypass_override(None);
    input.capture(&[0.3], &[0.4]);
    store.update(&snapshot, &nodes, 0, true);
    assert_eq!(trace(&store), [[0.3, 0.4], [0.2, -0.2], [0.1, -0.1]]);
    store.attach(&nodes, 96_000);
    assert!(trace(&store).is_empty());
}

#[test]
fn spectrogram_does_not_invalidate_between_columns() {
    let mut state = SpectrogramState::default();
    let mut fft = FftScratch::default();
    let params = Params::from_effect(None);
    let frames = [0.; 2 * 480];
    assert!(state.push(&frames, 48_000., &mut fft, &params));
    for _ in 0..2 {
        assert!(!state.push(&frames, 48_000., &mut fft, &params));
    }
    assert!(state.push(&frames, 48_000., &mut fft, &params));
}
