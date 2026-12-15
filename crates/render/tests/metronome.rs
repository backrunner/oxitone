#[path = "common/allocations.rs"]
mod allocations;
mod common;
use oxitone_render::{builtin_registry, RenderGraph, RenderGraphOptions, SampleStore};

#[test]
fn runtime_toggle_and_click_render_never_allocate_or_reset_transport() {
    let mut graph = RenderGraph::compile(
        &common::base_snapshot(),
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &RenderGraphOptions {
            master_limiter: false,
            metronome_level: Some(0.5),
            ..Default::default()
        },
    )
    .unwrap();
    graph.transport_mut().begin_render(0);
    let mut left = [0.; 128];
    let mut right = [0.; 128];
    for enabled in [false, true, false, true] {
        graph.seek(24000);
        let before = graph.transport().cursor;
        let counts = allocations::count(|| {
            graph.set_metronome_enabled(enabled);
            graph.process_block(&mut left, &mut right);
        });
        assert_eq!(counts, (0, 0));
        assert_eq!(graph.transport().cursor, before + 128);
        assert_eq!(left, right);
        assert_eq!(left.iter().any(|s| s.abs() > 0.1), enabled);
    }
}

#[test]
fn metronome_aligns_with_pdc_compensated_audio_when_latent_inserts_are_present() {
    let mut snapshot = common::base_snapshot();
    let clipper = common::effect_ref("oxitone.clipper", &[("driveDb", 0.0)]);
    snapshot.channels.push(common::channel(
        "chn_a",
        "mix_master",
        common::wavetable_ref(&[]),
        vec![clipper],
    ));
    snapshot
        .mixer_channels
        .push(common::mixer_channel("mix_master", vec![], vec![]));

    let mut graph = RenderGraph::compile(
        &snapshot,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &RenderGraphOptions {
            master_limiter: false,
            metronome_level: Some(0.5),
            ..Default::default()
        },
    )
    .unwrap();
    let pdc = graph.graph_latency_frames() as usize;
    assert_eq!(pdc, 72);
    graph.transport_mut().begin_render(0);
    let mut left = [0.0f32; 256];
    let mut right = [0.0f32; 256];
    for chunk_idx in 0..2 {
        let start = chunk_idx * 128;
        graph.process_block(
            &mut left[start..start + 128],
            &mut right[start..start + 128],
        );
    }
    assert!(
        left[..pdc].iter().all(|&s| s == 0.0),
        "metronome fired before PDC offset {pdc}"
    );
    assert!(
        left[pdc..pdc + 32].iter().any(|&s| s.abs() > 0.1),
        "metronome did not fire at PDC offset {pdc}"
    );
}

#[test]
fn seek_to_round_half_up_beat_never_skips_click_and_pdc_seek_has_no_phantom_click() {
    let mut snapshot = common::base_snapshot();
    snapshot.tempo_map[0].bpm = 130.0;
    let clipper = common::effect_ref("oxitone.clipper", &[("driveDb", 0.0)]);
    snapshot.channels.push(common::channel(
        "chn_a",
        "mix_master",
        common::wavetable_ref(&[]),
        vec![clipper],
    ));
    snapshot
        .mixer_channels
        .push(common::mixer_channel("mix_master", vec![], vec![]));

    let mut graph = RenderGraph::compile(
        &snapshot,
        &builtin_registry().unwrap(),
        &SampleStore::new(None),
        &RenderGraphOptions {
            master_limiter: false,
            metronome_level: Some(0.5),
            ..Default::default()
        },
    )
    .unwrap();
    let pdc = graph.graph_latency_frames() as usize;
    assert_eq!(pdc, 72);
    graph.transport_mut().begin_render(0);

    // At 130 BPM / 48 kHz, beat 1 rounds half-up to frame 22_154 (> exact 22_153.846).
    let beat_one_frame = 22_154;
    graph.seek(beat_one_frame);
    let mut left = [0.0f32; 256];
    let mut right = [0.0f32; 256];
    graph.process_block(&mut left[..128], &mut right[..128]);
    graph.process_block(&mut left[128..], &mut right[128..]);
    assert!(left[..pdc].iter().all(|&s| s == 0.0));
    assert!(
        left[pdc..pdc + 32].iter().any(|&s| s.abs() > 0.1),
        "beat 1 click was skipped after seeking to round-half-up beat frame {beat_one_frame}"
    );

    // Seeking 10 frames past beat 1 (within the 72-frame PDC window) must not replay beat 1.
    graph.seek(beat_one_frame + 10);
    left.fill(0.0);
    right.fill(0.0);
    graph.process_block(&mut left[..128], &mut right[..128]);
    graph.process_block(&mut left[128..], &mut right[128..]);
    assert!(
        left.iter().all(|&s| s == 0.0),
        "phantom pre-seek metronome click fired when pdc_offset > 0"
    );
}
