use std::collections::BTreeMap;
use std::sync::Arc;

use oxitone_core::wire::ResampleQuality;
use oxitone_graph::abi::PluginInstance;

use super::SamplerPlugin;
use crate::sample_voice::{SampleVoice, VoiceStart};
use crate::testutil::*;

fn configured(
    params: &BTreeMap<String, f64>,
    sample: Arc<oxitone_samples::PreparedSample>,
) -> Box<dyn PluginInstance> {
    let resources = BTreeMap::from([("sample".to_string(), "s1".to_string())]);
    let samples = MapSamples(BTreeMap::from([("s1".to_string(), sample)]));
    let mut instance = create_v3(
        &SamplerPlugin,
        &host(),
        params,
        Some(&resources),
        None,
        Some(&samples),
    )
    .expect("valid config");
    instance.prepare(48_000.0, 128);
    instance
}

#[test]
fn high_pitch_startup_has_no_first_block_chirp() {
    let channel: Vec<f32> = (0..48_000)
        .map(|i| (core::f64::consts::TAU * 1_000.0 * i as f64 / 48_000.0).sin() as f32)
        .collect();
    let params = BTreeMap::from([("amp.attack".to_string(), 0.0001)]);
    let mut instance = configured(&params, Arc::new(prepared(vec![channel], None)));
    let (l, _) = run(
        instance.as_mut(),
        &[Block {
            notes: vec![note_on(0, 84, 1.0)],
            params: vec![],
        }],
    );
    let crossings = l[16..FRAMES]
        .windows(2)
        .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
        .count();
    assert!(
        crossings >= 8,
        "expected ~9 rising crossings for 4 kHz in block 0, got {crossings}"
    );
}

#[test]
fn non_looped_end_fades_out_smoothly() {
    let params = BTreeMap::from([("amp.attack".to_string(), 0.0001)]);
    let sample = Arc::new(prepared(vec![vec![0.8f32; 2048]], None));
    let mut instance = configured(&params, sample);
    let blocks: Vec<Block> = std::iter::once(Block {
        notes: vec![note_on(0, 60, 1.0)],
        params: vec![],
    })
    .chain(silence(20))
    .collect();
    let (l, _) = run(instance.as_mut(), &blocks);
    let max_step = l[1800..2300]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(
        max_step < 0.05,
        "non-looped sample end should fade smoothly, max_step={max_step}"
    );
}

#[test]
fn high_rate_filter_tail_and_tight_tail_loop_crossfade_remain_continuous() {
    let mut voice = SampleVoice::with_quality(ResampleQuality::Sinc256, 48_000.0, 128);
    voice.start(VoiceStart {
        note: 84,
        rate: 4.0,
        base: 0,
        stream_len: 1024,
        loop_region: None,
        reverse: false,
        gain: 1.0,
        pan: 0.0,
        adsr: (0.0, 0.0, 1.0, 0.01),
    });
    assert!(
        voice.filter_tail_frames() >= 128,
        "upsampled rate > 1 must reserve full half-kernel output tail, got {}",
        voice.filter_tail_frames()
    );

    // Loop with both short pre-loop head (`start = 32 < loop_xfade`) and short post-loop tail
    // (`stream_len - end = 10 < loop_xfade`) must wrap without dropping to zero mid-crossfade.
    let params = BTreeMap::from([
        ("loop".to_string(), 1.0),
        ("amp.attack".to_string(), 0.0001),
    ]);
    let dc_sample = Arc::new(prepared(vec![vec![0.75f32; 1000]], Some((32, 990))));
    let mut instance = configured(&params, dc_sample);
    let blocks: Vec<Block> = std::iter::once(Block {
        notes: vec![note_on(0, 60, 1.0)],
        params: vec![],
    })
    .chain(silence(30))
    .collect();
    let (l, _) = run(instance.as_mut(), &blocks);
    let min_steady = l[256..3500].iter().copied().fold(f32::INFINITY, f32::min);
    assert!(
        min_steady > 0.65,
        "tight-margin loop crossfade dipped unexpectedly: min_steady={min_steady}"
    );
}
