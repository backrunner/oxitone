#[path = "common/allocations.rs"]
mod allocations;
mod common;

use common::*;
use oxitone_render::{
    builtin_registry, render_wav, BitDepth, DitherMode, RenderGraph, RenderGraphOptions,
    RenderOptions, SampleStore, StemMode,
};
use std::collections::BTreeMap;

fn vis(
    id: &str,
    instance_id: &str,
    bypass: Option<bool>,
    mix: Option<f64>,
) -> oxitone_core::wire::EffectRef {
    let mut e = effect_ref(id, &[]);
    e.instance_id = Some(instance_id.into());
    e.bypass = bypass;
    e.mix = mix;
    e
}

fn rms(interleaved: &[f32]) -> f64 {
    if interleaved.is_empty() {
        return 0.0;
    }
    let sum: f64 = interleaved
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum();
    (sum / interleaved.len() as f64).sqrt()
}

#[test]
fn channel_and_bus_visualizer_taps_track_pre_and_post_fx_signals_with_bypass() {
    let mut s = base_snapshot();
    s.tracks.push(track("trk_a", &["chn_a"], &["pcl_a"], &[]));
    s.tracks.push(track("trk_b", &["chn_b"], &["pcl_b"], &[]));
    s.patterns.push(pattern(
        "pat_hi",
        (4, 1),
        vec![note(72, (0, 1), (2, 1), 0.9)],
    ));
    s.pattern_clips
        .push(pattern_clip("pcl_a", "pat_hi", "trk_a", (0, 1), (4, 1)));
    s.pattern_clips
        .push(pattern_clip("pcl_b", "pat_hi", "trk_b", (0, 1), (4, 1)));
    s.channels.push(channel(
        "chn_a",
        "mix_sub",
        wavetable_ref(&[]),
        vec![
            vis("oxitone.spectrum", "vis_ch_pre", None, None),
            effect_ref(
                "oxitone.filter",
                &[("mode", 0.0), ("slope", 1.0), ("cutoffHz", 50.0)],
            ),
            vis("oxitone.oscilloscope", "vis_ch_post", None, None),
        ],
    ));
    s.channels
        .push(channel("chn_b", "mix_master", wavetable_ref(&[]), vec![]));
    s.mixer_channels = vec![
        mixer_channel("mix_sub", vec![], vec![]),
        mixer_channel(
            "mix_master",
            vec![
                vis("oxitone.loudness", "vis_bus_pre", None, None),
                effect_ref(
                    "oxitone.filter",
                    &[("mode", 0.0), ("slope", 1.0), ("cutoffHz", 50.0)],
                ),
                vis("oxitone.vectorscope", "vis_bus_post", None, None),
            ],
            vec![],
        ),
    ];

    let registry = builtin_registry().unwrap();
    let store = SampleStore::new(None);
    let mut graph =
        RenderGraph::compile(&s, &registry, &store, &RenderGraphOptions::default()).unwrap();
    let telemetry = graph.enable_preview();
    assert_eq!(telemetry.inserts.len(), 4);

    graph.transport_mut().begin_render(0);
    let (mut l, mut r) = ([0.0_f32; 128], [0.0_f32; 128]);
    for _ in 0..24 {
        assert_eq!(
            allocations::count(|| graph.process_block(&mut l, &mut r)),
            (0, 0)
        );
    }

    let tap_of = |instance_id: &str| {
        telemetry
            .inserts
            .iter()
            .find(|n| n.instance_id.as_deref() == Some(instance_id))
            .unwrap()
            .tap
            .clone()
    };

    let ch_pre = tap_of("vis_ch_pre");
    let ch_post = tap_of("vis_ch_post");
    let bus_pre = tap_of("vis_bus_pre");
    let bus_post = tap_of("vis_bus_post");

    let mut buf = vec![0.0_f32; 128 * 24 * 2];
    let n_ch_pre = ch_pre.read_frames(&mut buf);
    let ch_pre_rms = rms(&buf[..n_ch_pre * 2]);
    let n_ch_post = ch_post.read_frames(&mut buf);
    let ch_post_rms = rms(&buf[..n_ch_post * 2]);
    assert_eq!(n_ch_pre, 128 * 24);
    assert_eq!(n_ch_post, 128 * 24);
    assert!(ch_pre_rms > 0.05 && ch_post_rms < ch_pre_rms * 0.25);

    let n_bus_pre = bus_pre.read_frames(&mut buf);
    let bus_pre_rms = rms(&buf[..n_bus_pre * 2]);
    let n_bus_post = bus_post.read_frames(&mut buf);
    let bus_post_rms = rms(&buf[..n_bus_post * 2]);
    assert_eq!(n_bus_pre, 128 * 24);
    assert_eq!(n_bus_post, 128 * 24);
    assert!(bus_pre_rms > 0.05 && bus_post_rms < bus_pre_rms * 0.25);

    // Override bypass on vis_ch_pre pauses capture without allocating or stopping siblings.
    ch_pre.set_bypass_override(Some(true));
    for _ in 0..4 {
        graph.process_block(&mut l, &mut r);
    }
    assert_eq!(ch_pre.read_frames(&mut buf), 0);
    assert_eq!(ch_post.read_frames(&mut buf), 128 * 4);
    ch_pre.set_bypass_override(None);
    graph.process_block(&mut l, &mut r);
    assert_eq!(ch_pre.read_frames(&mut buf), 128);
}

#[test]
fn without_enable_preview_all_five_visualizers_leave_audio_and_wav_byte_identical() {
    let mut base = base_snapshot();
    base.tracks
        .push(track("trk_a", &["chn_a"], &["pcl_a"], &[]));
    base.patterns.push(pattern(
        "pat_a",
        (2, 1),
        vec![note(64, (0, 1), (1, 1), 0.85)],
    ));
    base.pattern_clips
        .push(pattern_clip("pcl_a", "pat_a", "trk_a", (0, 1), (2, 1)));
    base.channels.push(channel(
        "chn_a",
        "mix_master",
        wavetable_ref(&[]),
        vec![effect_ref("oxitone.eq", &[("band2.gainDb", 4.5)])],
    ));
    base.mixer_channels = vec![mixer_channel(
        "mix_master",
        vec![effect_ref("oxitone.limiter", &[("ceilingDb", -1.0)])],
        vec![],
    )];

    let mut with_vis = base.clone();
    with_vis.channels[0].effect_chain.extend([
        effect_ref(
            "oxitone.spectrum",
            &[("floorDb", -108.0), ("peakHold", 1.0)],
        ),
        oxitone_core::wire::EffectRef {
            bypass: Some(true),
            mix: Some(0.25),
            parameters: BTreeMap::from([("gainDb".into(), 12.0), ("freeze".into(), 1.0)]),
            ..vis("oxitone.oscilloscope", "vis_o", Some(true), Some(0.25))
        },
        vis("oxitone.vectorscope", "vis_v", Some(false), Some(0.5)),
    ]);
    with_vis.mixer_channels[0].inserts.extend([
        vis("oxitone.spectrogram", "vis_sg", Some(false), Some(0.1)),
        vis("oxitone.loudness", "vis_lu", Some(true), Some(0.0)),
    ]);

    let registry = builtin_registry().unwrap();
    let store = SampleStore::new(None);

    let mut plain_graph =
        RenderGraph::compile(&base, &registry, &store, &RenderGraphOptions::default()).unwrap();
    let mut vis_graph =
        RenderGraph::compile(&with_vis, &registry, &store, &RenderGraphOptions::default()).unwrap();
    plain_graph.transport_mut().begin_render(0);
    vis_graph.transport_mut().begin_render(0);
    let (mut pl, mut pr, mut vl, mut vr) = ([0.0; 128], [0.0; 128], [0.0; 128], [0.0; 128]);
    for _ in 0..32 {
        plain_graph.process_block(&mut pl, &mut pr);
        assert_eq!(
            allocations::count(|| vis_graph.process_block(&mut vl, &mut vr)),
            (0, 0)
        );
        assert_eq!(pl.map(f32::to_bits), vl.map(f32::to_bits));
        assert_eq!(pr.map(f32::to_bits), vr.map(f32::to_bits));
    }

    let dir = out_dir("visualizer_wav_parity");
    let wav_a = dir.join("plain.wav");
    let wav_b = dir.join("with_vis.wav");
    let opts = |path| RenderOptions {
        bit_depth: BitDepth::Float32,
        dither: DitherMode::None,
        stems: StemMode::None,
        tail_seconds: Some(0.0),
        ..RenderOptions::new(path)
    };
    render_wav(&base, &registry, &store, &opts(&wav_a)).unwrap();
    render_wav(&with_vis, &registry, &store, &opts(&wav_b)).unwrap();
    assert_eq!(
        std::fs::read(&wav_a).unwrap(),
        std::fs::read(&wav_b).unwrap()
    );
}
