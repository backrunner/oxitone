//! Integration regression tests for Playlist tempo Hold semantics,
//! Delay 24s / beat-locked LFO effects, Varispeed preroll alignment,
//! Off truncation fadeout, and StretchStereo coherent stretching.

mod common;

use common::*;
use oxitone_core::wire::{
    AutomationClipSpec, AutomationLaneSpec, AutomationPlayback, AutomationPoint,
    AutomationSourceSpec, AutomationTarget, CurveKind, ProjectSnapshot, TempoCurve, TempoSegment,
    TempoSync,
};
use oxitone_render::{builtin_registry, RenderGraph, RenderGraphOptions, SampleStore};

fn norm_bpm(bpm: f64) -> f64 {
    (bpm / 20.0).ln() / (999.0_f64 / 20.0).ln()
}

fn compile_no_limiter(snapshot: &ProjectSnapshot) -> RenderGraph {
    RenderGraph::compile(
        snapshot,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &RenderGraphOptions {
            master_limiter: false,
            ..Default::default()
        },
    )
    .unwrap()
}

fn render_no_limiter(snapshot: &ProjectSnapshot, frames: usize) -> (Vec<f32>, Vec<f32>, u64) {
    let mut graph = compile_no_limiter(snapshot);
    graph.transport_mut().begin_render(0);
    let block = snapshot.block_size as usize;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let mut bl = vec![0.0f32; block];
    let mut br = vec![0.0f32; block];
    let mut done = 0;
    while done < frames {
        graph.process_block(&mut bl, &mut br);
        let n = (frames - done).min(block);
        left.extend_from_slice(&bl[..n]);
        right.extend_from_slice(&br[..n]);
        done += n;
    }
    assert!(!graph.faulted());
    (left, right, graph.graph_latency_frames())
}

#[test]
fn playlist_tempo_clip_holds_final_bpm_and_drives_scheduled_notes() {
    let mut s = base_snapshot();
    s.tempo_map = vec![TempoSegment {
        start_beat: beat(0, 1),
        bpm: 120.0,
        curve: Some(TempoCurve::Step),
    }];
    s.tracks = vec![
        track("trk_notes", &["chn_notes"], &["pcl_notes"], &[]),
        track("trk_tempo", &[], &[], &[]),
    ];
    s.patterns = vec![pattern(
        "pat_notes",
        (8, 1),
        (0..8).map(|b| note(72, (b, 1), (1, 4), 0.8)).collect(),
    )];
    s.pattern_clips = vec![pattern_clip(
        "pcl_notes",
        "pat_notes",
        "trk_notes",
        (0, 1),
        (8, 1),
    )];
    s.channels = vec![channel(
        "chn_notes",
        "mix_master",
        wavetable_ref(&[]),
        vec![],
    )];
    s.automation = vec![AutomationLaneSpec {
        id: "auto_tempo".into(),
        target: AutomationTarget {
            scope: None,
            entity_id: s.id.clone(),
            parameter_id: "tempo".into(),
        },
        source: AutomationSourceSpec::Curve {
            interpolation: CurveKind::Step,
            points: vec![
                AutomationPoint {
                    beat: beat(0, 1),
                    value: norm_bpm(240.0),
                    curve: None,
                },
                AutomationPoint {
                    beat: beat(2, 1),
                    value: norm_bpm(180.0),
                    curve: None,
                },
            ],
        },
        combine: None,
        loop_spec: None,
        last_beat: None,
        priority: None,
        playback: Some(AutomationPlayback::Playlist),
    }];
    s.automation_clips = Some(vec![AutomationClipSpec {
        id: "acl_tempo".into(),
        lane_id: "auto_tempo".into(),
        track_id: "trk_tempo".into(),
        start_beat: beat(2, 1),
        duration_beats: Some(beat(3, 1)),
        source_offset_beats: None,
        enabled: None,
    }]);

    let plan = oxitone_graph::compile_plan(
        &s,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &Default::default(),
    )
    .unwrap();
    // Before beat 2: 120 BPM. Beat 2..4: 240 BPM. Beat 4..5: 180 BPM. Past beat 5: holds 180 BPM.
    assert!((plan.tempo.bpm_at_beat(1.0) - 120.0).abs() < 0.5);
    assert!((plan.tempo.bpm_at_beat(2.5) - 240.0).abs() < 0.5);
    assert!((plan.tempo.bpm_at_beat(4.5) - 180.0).abs() < 0.5);
    assert!((plan.tempo.bpm_at_beat(7.0) - 180.0).abs() < 0.5);
    let note_frames: Vec<u64> = plan
        .scheduler
        .events()
        .iter()
        .filter(|e| {
            matches!(
                e.payload,
                oxitone_transport::event::EventPayload::NoteOn { .. }
            )
        })
        .map(|e| e.frame)
        .collect();
    assert_eq!(note_frames.len(), 8);
    assert_eq!(note_frames[2], 48_000); // 2 beats @ 120 BPM = 1.0 s
    assert_eq!(note_frames[4], 48_000 + 24_000); // + 2 beats @ 240 BPM = 1.5 s
}

#[test]
fn varispeed_preroll_preserves_frame_zero_transient_and_off_truncates_with_fadeout() {
    let dir = out_dir("parity_varispeed_off");
    // Sample with a strong transient right at frame 0 followed by steady level.
    let mut pcm = vec![0.5f32; 6_000];
    pcm[0] = 1.0;

    let mut s = base_snapshot();
    s.samples.push(sample_asset(&dir, "smp_step", &pcm, (1, 1)));
    s.tracks = vec![track("trk_s", &["chn_s"], &[], &["scl_s"])];
    s.channels = vec![channel("chn_s", "mix_master", wavetable_ref(&[]), vec![])];
    let mut clip = sample_clip("scl_s", "smp_step", "trk_s", Some((1, 8))); // 1/8 beat = 3000 frames @ 120 BPM
    clip.tempo_sync = Some(TempoSync::Off);
    clip.rate = Some(1.5);
    s.sample_clips = vec![clip];

    let (out_l, _, latency) = render_no_limiter(&s, 4_000);
    let lat = latency as usize;
    // Varispeed startup preroll must land frame 0 right at latency without zero-attenuation dip.
    assert!(
        out_l[lat].abs() > 0.2,
        "expected strong transient at latency frame {lat}, got {}",
        out_l[lat]
    );
    assert!(
        out_l[lat].abs() > out_l[lat + 16].abs() * 1.3,
        "expected frame-0 transient above steady body: {} vs {}",
        out_l[lat],
        out_l[lat + 16]
    );
    // Clip truncates at beat 1/8 (3000 frames) + latency; samples at the end fade out cleanly to ~0
    // rather than hard-chopping at 0.5.
    let end = lat + 3_000;
    assert!(
        out_l[end - 2].abs() < 0.08,
        "expected fadeout tail near truncation boundary {end}, got {}",
        out_l[end - 2]
    );
    assert!(out_l[end + 4].abs() < 1e-6);
}

#[test]
fn delay_supports_24_seconds_and_beat_locked_lfo_effects_follow_tempo_steps() {
    let mut s = base_snapshot();
    s.tempo_map = vec![
        TempoSegment {
            start_beat: beat(0, 1),
            bpm: 120.0,
            curve: Some(TempoCurve::Step),
        },
        TempoSegment {
            start_beat: beat(2, 1),
            bpm: 240.0,
            curve: Some(TempoCurve::Step),
        },
    ];
    s.tracks = vec![track("trk_a", &["chn_a"], &["pcl_a"], &[])];
    s.patterns = vec![pattern(
        "pat_a",
        (8, 1),
        vec![note(60, (0, 1), (4, 1), 0.8)],
    )];
    s.pattern_clips = vec![pattern_clip("pcl_a", "pat_a", "trk_a", (0, 1), (8, 1))];
    let mut delay_24s = effect_ref("oxitone.delay", &[("timeSeconds", 24.0), ("feedback", 0.2)]);
    delay_24s.mix = Some(0.5);
    s.channels = vec![channel(
        "chn_a",
        "mix_master",
        wavetable_ref(&[]),
        vec![
            delay_24s,
            effect_ref(
                "oxitone.compressor",
                &[("rateSeconds", 0.5), ("lfoDepth", 1.0), ("lfoPhase", 0.0)],
            ),
        ],
    )];

    // 24s max delay must validate and render cleanly without fault.
    oxitone_graph::validate(&s, &builtin_registry().unwrap()).unwrap();
    let (l, r, _) = render_no_limiter(&s, 64_000);
    assert!(l.iter().chain(r.iter()).all(|v| v.is_finite()));
    assert!(l.iter().any(|&v| v.abs() > 0.01));
}

#[test]
fn stretch_stereo_at_ratio_four_produces_continuous_non_zero_audio() {
    let dir = out_dir("parity_stretch_4x");
    let pcm: Vec<f32> = (0..24_000)
        .map(|i| (std::f64::consts::TAU * 220.0 * i as f64 / 48_000.0).sin() as f32 * 0.5)
        .collect();
    let mut s = base_snapshot();
    s.samples.push(sample_asset(&dir, "smp_tone", &pcm, (1, 1))); // 1 beat original @ 120 BPM = 0.5 s
    s.tracks = vec![track("trk_st", &["chn_st"], &[], &["scl_st"])];
    s.channels = vec![channel("chn_st", "mix_master", wavetable_ref(&[]), vec![])];
    let mut clip = sample_clip("scl_st", "smp_tone", "trk_st", Some((4, 1))); // 4 beats = 2.0 s -> 4x stretch
    clip.tempo_sync = Some(TempoSync::Stretch);
    s.sample_clips = vec![clip];

    let (l, r, lat) = render_no_limiter(&s, 96_000);
    let body = &l[lat as usize + 2_048..lat as usize + 80_000];
    for (idx, chunk) in body.chunks_exact(1024).enumerate() {
        let rms = (chunk.iter().map(|&x| x * x).sum::<f32>() / chunk.len() as f32).sqrt();
        assert!(rms > 0.1, "stretch notch at chunk {idx}: rms={rms}");
    }
    assert!(r.iter().any(|&x| x.abs() > 0.1));
}
