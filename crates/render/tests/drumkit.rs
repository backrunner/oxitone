#[path = "common/allocations.rs"]
mod allocations;
mod common;

use common::*;
use oxitone_core::wire::{AutomationLaneSpec, AutomationSourceSpec, AutomationTarget, WaveKind};
use oxitone_render::{render_wav, RenderGraph, RenderOptions, SampleStore};

#[test]
fn drumkit_renders_choke_automation_and_is_allocation_free() {
    let dir = out_dir("drumkit");
    let kick_sig: Vec<f32> = (0..24_000)
        .map(|i| {
            let t = i as f64 / 48_000.0;
            ((std::f64::consts::TAU * 60.0 * t).sin() * (-t * 10.0).exp() * 0.4) as f32
        })
        .collect();
    let hat_sig: Vec<f32> = (0..24_000)
        .map(|i| {
            let t = i as f64 / 48_000.0;
            ((std::f64::consts::TAU * 7500.0 * t).sin() * (-t * 4.0).exp() * 0.3) as f32
        })
        .collect();

    let mut s = base_snapshot();
    s.samples
        .push(sample_asset(&dir, "smp_kick", &kick_sig, (1, 1)));
    s.samples
        .push(sample_asset(&dir, "smp_hat", &hat_sig, (1, 1)));

    let mut instrument = wavetable_ref(&[("playMode", 0.0), ("kick.level", 1.1)]);
    instrument.plugin_id = "oxitone.drumkit".into();
    instrument.resources = Some(std::collections::BTreeMap::from([
        ("pad_0".into(), "smp_kick".into()),
        ("pad_1".into(), "smp_hat".into()),
    ]));
    instrument.state = Some(serde_json::json!({
        "version": 1,
        "regions": [
            {"resource": "pad_0", "rootKey": 36, "keyRange": [36, 36], "velocityRange": [1, 127], "role": "kick", "pan": 0.0, "chokeGroup": 0},
            {"resource": "pad_1", "rootKey": 46, "keyRange": [46, 46], "velocityRange": [1, 127], "role": "hat", "pan": 0.35, "chokeGroup": 1},
            {"resource": "pad_1", "rootKey": 42, "keyRange": [42, 42], "velocityRange": [1, 127], "role": "hat", "pan": 0.35, "chokeGroup": 1, "gain": 0.25}
        ]
    }));

    s.channels
        .push(channel("chn_kit", "mix_master", instrument, vec![]));
    s.tracks
        .push(track("trk_kit", &["chn_kit"], &["pcl_kit"], &[]));
    s.patterns.push(pattern(
        "pat_kit",
        (2, 1),
        vec![
            note(36, (0, 1), (1, 16), 0.95),
            note(46, (1, 2), (1, 16), 0.9),
            note(42, (1, 1), (1, 16), 0.7),
        ],
    ));
    s.pattern_clips.push(pattern_clip(
        "pcl_kit",
        "pat_kit",
        "trk_kit",
        (0, 1),
        (2, 1),
    ));
    s.automation.push(AutomationLaneSpec {
        priority: None,
        playback: None,
        id: "auto_tone".into(),
        target: AutomationTarget {
            scope: None,
            entity_id: "chn_kit".into(),
            parameter_id: "tone".into(),
        },
        source: AutomationSourceSpec::Wave {
            wave: WaveKind::Sine,
            period_beats: beat(2, 1),
            phase: None,
            min: Some(0.2),
            max: Some(0.9),
            pulse_width: None,
        },
        combine: None,
        loop_spec: None,
        last_beat: None,
    });

    let registry = oxitone_render::builtin_registry().unwrap();
    let store = SampleStore::new(None);
    let mut graph = RenderGraph::compile(&s, &registry, &store, &Default::default()).unwrap();
    graph.transport_mut().begin_render(0);
    let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
    let mut peak = 0.0f32;
    assert_eq!(
        allocations::count(|| {
            for _ in 0..3 {
                graph.seek(0);
                for _ in 0..160 {
                    graph.process_block(&mut l, &mut r);
                    for v in l {
                        peak = peak.max(v.abs());
                    }
                }
            }
        }),
        (0, 0)
    );
    assert!(peak > 0.01 && peak.is_finite());

    let wav_path = dir.join("drumkit-render.wav");
    let mut options = RenderOptions::new(&wav_path);
    options.tail_seconds = Some(0.25);
    let report = render_wav(&s, &registry, &store, &options).unwrap();
    assert!(!report.files.is_empty());
    assert!(wav_path.exists());

    // Validation checks: missing sample and missing state.
    s.channels[0]
        .instrument
        .resources
        .as_mut()
        .unwrap()
        .insert("pad_0".into(), "smp_missing".into());
    assert_eq!(
        oxitone_graph::validate(&s, &registry).unwrap_err().code,
        oxitone_core::codes::INVALID_PROJECT
    );
    s.channels[0].instrument.state = None;
    assert!(oxitone_graph::validate(&s, &registry).is_err());
}
