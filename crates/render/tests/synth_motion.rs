//! Full graph parity and realtime boundaries for morph/layers/note-triggered LFO.
#[path = "common/allocations.rs"]
mod allocations;
mod common;
use common::*;
use oxitone_core::wire::ProjectSnapshot;
use oxitone_render::{RenderGraph, SampleStore};

fn project(block: u32, voices: u8) -> ProjectSnapshot {
    let mut s = base_snapshot();
    s.block_size = block;
    s.channels = vec![channel(
        "chn_s",
        "mix_master",
        wavetable_ref(&[
            ("oscA.unison", 3.),
            ("oscA.morphTo", 5.),
            ("oscA.position", 0.4),
            ("oscA.phase", 0.2),
            ("oscA.phaseSpread", 0.6),
            ("oscB.wavetable", 4.),
            ("oscB.morphTo", 2.),
            ("oscB.position", 0.3),
            ("osc.mix", 0.2),
            ("sub.level", 0.1),
            ("sub.wave", 4.),
            ("sub.octave", -2.),
            ("oscA.octave", 1.),
            ("oscB.octave", -1.),
            ("oscA.bank", 2.),
            ("oscA.warpMode", 2.),
            ("oscA.warp", 0.3),
            ("fm", 0.15),
            ("amp.decayCurve", -0.5),
            ("mod.0.source", 2.),
            ("mod.0.target", 2.),
            ("mod.0.amount", 0.3),
            ("mod.1.source", 8.),
            ("mod.1.target", 9.),
            ("mod.1.amount", 0.1),
            ("noise.level", 0.02),
            ("filter.cutoff", 2400.),
            ("filterEnv.amount", 12.),
            ("lfo.rateHz", 5.3),
            ("lfo.pitch", 0.7),
            ("lfo.cutoff", 9.),
            ("lfo.positionA", 0.3),
            ("lfo.positionB", -0.2),
            ("lfo.level", 0.2),
            ("amp.release", 0.02),
        ]),
        vec![
            effect_ref("oxitone.distortion", &[("driveDb", 8.)]),
            effect_ref("oxitone.multiband", &[("depth", 0.2)]),
        ],
    )];
    s.tracks = vec![track("trk_s", &["chn_s"], &["pcl_s"], &[])];
    // Start at frame 17: a voice's control cycle must survive host block splits.
    let mut notes = (0..voices)
        .map(|i| note(36 + i, (17, 24000), (1, 2), 0.3))
        .collect::<Vec<_>>();
    notes.push(note(72, (17041, 24000), (1, 2), 0.4));
    s.patterns = vec![pattern("pat_s", (4, 1), notes)];
    s.pattern_clips = vec![pattern_clip("pcl_s", "pat_s", "trk_s", (0, 1), (4, 1))];
    s
}

#[test]
fn note_triggered_motion_matches_across_host_block_sizes() {
    let (reference_l, reference_r, _) = render_frames(&project(128, 3), 48000);
    assert!(reference_l.iter().any(|v| v.abs() > 0.01));
    for block in [64, 256] {
        let (left, right, _) = render_frames(&project(block, 3), 48000);
        let delta = left
            .iter()
            .chain(&right)
            .zip(reference_l.iter().chain(&reference_r))
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        assert!(delta < 1e-5, "block {block}: max delta {delta}");
    }
}

#[test]
fn mono_and_legato_motion_keep_pitch_changes_sample_aligned() {
    for mode in [1., 2.] {
        let source = |block| {
            let mut s = project(block, 1);
            s.channels[0]
                .instrument
                .parameters
                .extend([("voiceMode".into(), mode), ("glide".into(), 0.03)]);
            s.patterns[0]
                .notes
                .push(note(67, (617, 24000), (1, 8), 0.4));
            s
        };
        let (a, b, _) = render_frames(&source(128), 24000);
        for block in [64, 256] {
            let (l, r, _) = render_frames(&source(block), 24000);
            let delta = a
                .iter()
                .chain(&b)
                .zip(l.iter().chain(&r))
                .map(|(a, b)| (a - b).abs())
                .fold(0f32, f32::max);
            assert!(delta < 1e-5, "mode {mode}, block {block}: {delta}");
        }
    }
}

#[test]
fn motion_voice_stealing_seek_and_parameter_events_never_allocate_or_free() {
    let registry = oxitone_render::builtin_registry().unwrap();
    // 65 notes force stealing from the fixed 64-voice pool.
    let mut graph = RenderGraph::compile(
        &project(128, 65),
        &registry,
        &SampleStore::new(None),
        &Default::default(),
    )
    .unwrap();
    graph
        .enqueue_parameter(&oxitone_render::ParameterEventInput {
            entity_id: "chn_s".into(),
            parameter_id: "lfo.positionA".into(),
            value: 0.5,
            at_frame: Some(97),
        })
        .unwrap();
    graph.transport_mut().begin_render(0);
    let (mut left, mut right) = ([0.; 128], [0.; 128]);
    let counts = allocations::count(|| {
        for block in 0..150 {
            if block == 90 {
                graph.seek(0);
            }
            graph.process_block(&mut left, &mut right);
        }
    });
    assert_eq!(counts, (0, 0));
    assert!(!graph.faulted());
    assert!(left.iter().chain(&right).all(|v| v.is_finite()));
    assert!(left.iter().any(|v| v.abs() > 0.001));
}

#[test]
fn layered_oversampling_seek_and_automation_are_allocation_free() {
    let registry = oxitone_render::builtin_registry().unwrap();
    let mut snapshot = project(128, 3);
    let instrument = &mut snapshot.channels[0].instrument;
    instrument.state = Some(serde_json::json!({
        "version":1,"oversampling":4,"oscC":[(0..64).map(|i| (i as f64/32.) - 1.).collect::<Vec<_>>()]
    }));
    instrument.parameters.extend([
        ("oscC.level".into(), 0.28),
        ("filter2.routing".into(), 3.),
        ("mod.15.source".into(), 14.),
        ("mod.15.target".into(), 19.),
        ("mod.15.amount".into(), 0.41),
    ]);
    let mut graph = RenderGraph::compile(
        &snapshot,
        &registry,
        &SampleStore::new(None),
        &Default::default(),
    )
    .unwrap();
    graph
        .enqueue_parameter(&oxitone_render::ParameterEventInput {
            entity_id: "chn_s".into(),
            parameter_id: "oscC.pitch".into(),
            value: 7.,
            at_frame: Some(95),
        })
        .unwrap();
    graph.transport_mut().begin_render(0);
    let (mut l, mut r) = ([0.; 128], [0.; 128]);
    let counts = allocations::count(|| {
        for i in 0..64 {
            if i == 32 {
                graph.seek(0);
            }
            graph.process_block(&mut l, &mut r);
        }
    });
    assert_eq!(counts, (0, 0));
    assert!(!graph.faulted());
    assert!(l.iter().any(|x| x.abs() > 0.001));
}

#[test]
fn hybrid_patch_preserves_cursors_on_seek_and_drives_real_insert_controls() {
    let mut s = project(128, 3);
    let inst = &mut s.channels[0].instrument;
    let pcm: Vec<_> = (0..4096)
        .map(|x| (std::f64::consts::TAU * x as f64 / 128.).sin())
        .collect();
    inst.parameters.insert("oscC.level".into(), 0.2);
    inst.parameters.insert("macro1".into(), 0.5);
    inst.state = Some(serde_json::json!({"version":1,"oversampling":2,
        "layers":{"oscB":{"source":{"mode":"granular","pcm":pcm,"sampleRate":48000,"rootHz":375}},
        "oscC":{"source":{"mode":"spectral","pcm":pcm,"sampleRate":48000,"rootHz":375}}},
        "performance":{"arp":{"order":"bounce","stepBeats":0.125},
          "insertMacros":[{"macro":1,"slot":0,"parameter":"driveDb","from":0,"to":16}]}}));
    let compile = |snapshot: &ProjectSnapshot| {
        RenderGraph::compile(
            snapshot,
            &oxitone_render::builtin_registry().unwrap(),
            &SampleStore::new(None),
            &Default::default(),
        )
    };
    let mut graph = compile(&s).unwrap();
    let mut reference = s.clone();
    reference.channels[0].instrument.state.as_mut().unwrap()["performance"]
        .as_object_mut()
        .unwrap()
        .remove("insertMacros");
    let mut fixed = compile(&reference).unwrap();
    graph
        .enqueue_parameter(&oxitone_render::ParameterEventInput {
            entity_id: "chn_s".into(),
            parameter_id: "macro1".into(),
            value: 1.,
            at_frame: Some(256),
        })
        .unwrap();
    graph.transport_mut().begin_render(0);
    fixed.transport_mut().begin_render(0);
    let (mut l, mut r, mut a, mut b) = ([0.; 128], [0.; 128], [0.; 128], [0.; 128]);
    let mut diff = 0.;
    let counts = allocations::count(|| {
        for i in 0..64 {
            graph.process_block(&mut l, &mut r);
            fixed.process_block(&mut a, &mut b);
            if i < 2 {
                assert_eq!(l, a);
            }
            diff += l.iter().zip(a).map(|(x, y)| (x - y).abs()).sum::<f32>();
        }
        graph.seek(0);
        graph.process_block(&mut l, &mut r);
    });
    assert_eq!(counts, (0, 0));
    assert!(!graph.faulted() && diff > 0.1);
    s.channels[0].instrument.state.as_mut().unwrap()["performance"]["insertMacros"][0]["slot"] =
        serde_json::json!(12);
    assert!(compile(&s).is_err());
}

#[test]
fn additive_and_noise_never_allocate_or_free_on_rt_path() {
    let registry = oxitone_render::builtin_registry().unwrap();
    for (plugin_id, param_id, value) in [
        ("oxitone.additive", "rolloff", 0.45),
        ("oxitone.noise", "filter.cutoff", 2200.0),
    ] {
        let mut snap = project(128, 8);
        snap.channels[0].instrument.plugin_id = plugin_id.into();
        snap.channels[0].instrument.parameters.clear();
        let mut graph = RenderGraph::compile(
            &snap,
            &registry,
            &SampleStore::new(None),
            &Default::default(),
        )
        .unwrap();
        graph
            .enqueue_parameter(&oxitone_render::ParameterEventInput {
                entity_id: "chn_s".into(),
                parameter_id: param_id.into(),
                value,
                at_frame: Some(73),
            })
            .unwrap();
        graph.transport_mut().begin_render(0);
        let (mut left, mut right) = ([0.; 128], [0.; 128]);
        let counts = allocations::count(|| {
            for block in 0..80 {
                if block == 40 {
                    graph.seek(0);
                }
                graph.process_block(&mut left, &mut right);
            }
        });
        assert_eq!(counts, (0, 0), "{plugin_id} allocated on RT thread");
        assert!(!graph.faulted(), "{plugin_id} faulted");
        assert!(left.iter().chain(&right).all(|v| v.is_finite()));
        assert!(left.iter().any(|v| v.abs() > 0.001));
    }
}
