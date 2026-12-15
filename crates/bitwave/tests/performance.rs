use oxitone_bitwave::Bitwave;
use oxitone_plugin::{
    NoteEvent,
    NoteEventKind::{NoteOff, NoteOn},
    OxiParameterEventV1 as Param, Plugin, ProcessBlock,
};

fn note(frame_offset: u32, pitch: u8, event_token: u64) -> NoteEvent {
    NoteEvent {
        frame_offset,
        pitch,
        kind: NoteOn,
        velocity: 0.8,
        event_token,
    }
}

fn off(frame: u32, pitch: u8, token: u64) -> NoteEvent {
    NoteEvent {
        kind: NoteOff,
        ..note(frame, pitch, token)
    }
}

fn param(frame_offset: u32, id: &str, value: f64) -> Param {
    let index = Bitwave::META
        .params_slice()
        .iter()
        .position(|p| p.id().to_bytes() == id.as_bytes())
        .unwrap();
    Param {
        frame_offset,
        parameter_index: index as u32,
        value,
    }
}

fn render(
    synth: &mut Bitwave,
    size: usize,
    frames: usize,
    notes: &[NoteEvent],
    parameters: &[Param],
) -> Vec<f32> {
    let mut left = vec![f32::NAN; frames];
    let mut right = left.clone();
    for start in (0..frames).step_by(size) {
        let end = (start + size).min(frames);
        let range = start as u32..end as u32;
        let block_notes = notes
            .iter()
            .filter(|e| range.contains(&e.frame_offset))
            .map(|e| NoteEvent {
                frame_offset: e.frame_offset - start as u32,
                ..*e
            })
            .collect::<Vec<_>>();
        let block_params = parameters
            .iter()
            .filter(|e| range.contains(&e.frame_offset))
            .map(|e| Param {
                frame_offset: e.frame_offset - start as u32,
                ..*e
            })
            .collect::<Vec<_>>();
        synth
            .process(&mut ProcessBlock {
                frames: end - start,
                sample_rate: 48000.0,
                inputs: &[],
                outputs: &mut [&mut left[start..end], &mut right[start..end]],
                sidechain: None,
                notes: &block_notes,
                parameters: &block_params,
                transport: None,
            })
            .unwrap();
    }
    assert!(left
        .iter()
        .chain(&right)
        .all(|s| s.is_finite() && s.abs() <= 0.95));
    left.extend(right);
    left
}

#[test]
fn release_is_sample_accurate_and_captured_at_note_on() {
    let mut synth = Bitwave::default();
    let out = render(
        &mut synth,
        64,
        128,
        &[note(5, 69, 1), off(100, 69, 1)],
        &[param(5, "release", 0.01), param(6, "release", 1.0)],
    );
    assert_eq!(out[..5], [0.0; 5]);
    assert_eq!(synth.latency_frames(), 36);
    assert!(out[6 + 36].abs() > 0.0);
    assert_eq!(synth.tail_frames(), 480 - 28 + 72);
    let tail = render(&mut synth, 32, 544, &[], &[]);
    assert!(tail[..452].iter().any(|x| x.abs() > 0.01));
    assert!(tail[452 + 72..544].iter().all(|&x| x == 0.0));
    assert_eq!(synth.tail_frames(), 0);
}

#[test]
fn tokened_overlap_releases_only_its_own_note_and_retrigger_keeps_the_new_gate() {
    let settings = [param(0, "release", 0.002), param(0, "vibrato", 0.0)];
    let expected = render(
        &mut Bitwave::default(),
        512,
        1024,
        &[note(0, 69, 1)],
        &settings,
    );
    let actual = render(
        &mut Bitwave::default(),
        128,
        1024,
        &[note(0, 69, 1), note(60, 69, 2), off(130, 69, 2)],
        &settings,
    );
    assert_eq!(expected[226 + 72..1024], actual[226 + 72..1024]);
    let out = render(
        &mut Bitwave::default(),
        64,
        512,
        &[note(0, 64, 0), note(128, 64, 0), off(128, 64, 0)],
        &settings,
    );
    assert!(out[300..512].iter().any(|v| v.abs() > 0.03));
}

#[test]
fn steal_prefers_releasing_then_oldest_and_stale_off_is_harmless() {
    let mut notes: Vec<_> = (0..8).map(|i| note(0, 60 + i, u64::from(i) + 1)).collect();
    notes.extend([
        off(256, 63, 4),
        note(256, 72, 9),
        note(320, 60, 10),
        off(384, 60, 1),
    ]);
    let settings = [param(0, "release", 0.8)];
    // Keep both phrases below the linked gain detector. Their note histories
    // differ, so comparing at full scale would also compare gain release.
    for event in &mut notes {
        event.velocity = 0.08;
    }
    let out = render(&mut Bitwave::default(), 128, 2048, &notes, &settings);
    notes.drain(..1);
    notes.retain(|n| n.event_token != 4 && n.kind == NoteOn);
    let expected = render(&mut Bitwave::default(), 128, 2048, &notes, &settings);
    assert_eq!(out[368 + 72..2048], expected[368 + 72..2048]);
}

#[test]
fn block_splits_do_not_change_modulation_or_same_frame_events() {
    let notes = [
        note(0, 64, 1),
        note(127, 69, 2),
        off(2430, 64, 1),
        off(7647, 69, 2),
    ];
    let params = [
        param(0, "arp", 3.0),
        param(0, "noise", 0.34),
        param(0, "sweep", 15.0),
        param(101, "noiseMode", 1.0),
        param(127, "dutyA", 3.0),
        param(129, "width", 0.56),
        param(220, "warmth", 0.86),
        param(254, "driveDb", 15.0),
        param(348, "toneHz", 3500.0),
        param(1292, "bits", 4.0),
        param(1292, "crush", 0.75),
        param(2024, "crushHz", 8600.0),
        param(3015, "clock", 1.0),
        param(6182, "interval", -7.0),
    ];
    let expected = render(&mut Bitwave::default(), 10000, 10000, &notes, &params);
    assert_ne!(expected[..10000], expected[10000..]);
    for size in [1, 37, 128, 512] {
        assert_eq!(
            expected,
            render(&mut Bitwave::default(), size, 10000, &notes, &params)
        );
    }
}

#[test]
fn reset_clears_noise_and_voices_but_keeps_the_mixer_target() {
    let mut synth = Bitwave::default();
    let notes = [note(0, 52, 1)];
    render(
        &mut synth,
        64,
        16,
        &notes,
        &[
            param(0, "noise", 0.7),
            param(0, "pulseB", 0.0),
            param(0, "warmth", 0.56),
            param(0, "crush", 0.61),
        ],
    );
    synth.reset();
    assert_eq!(synth.tail_frames(), 0);
    assert_eq!(render(&mut synth, 32, 32, &[], &[]), vec![0.0; 64]);
    let first = render(&mut synth, 128, 512, &notes, &[]);
    synth.reset();
    assert_eq!(first, render(&mut synth, 128, 512, &notes, &[]));
    assert_ne!(
        first,
        render(&mut Bitwave::default(), 128, 512, &notes, &[])
    );
}

#[test]
fn full_scale_stacks_are_bounded_and_gain_reaches_silence_in_two_ms() {
    let notes = std::array::from_fn::<_, 8, _>(|i| note(0, 69, (i + 1) as u64));
    let settings =
        ["volume", "noise", "pulseA", "pulseB", "triangle", "width"].map(|p| param(0, p, 1.0));
    let mut synth = Bitwave::default();
    let stack = render(&mut synth, 128, 512, &notes, &settings);
    assert!(stack.iter().any(|s| s.abs() > 0.5));
    let steady = render(&mut Bitwave::default(), 128, 768, &notes, &settings);
    let muted = render(&mut synth, 32, 256, &[], &[param(5, "volume", 0.0)]);
    assert_eq!(steady[512..517], muted[..5]);
    assert!(muted[36..100].iter().any(|s| s.abs() > 0.01));
    assert!(steady[512 + 101 + 72..768].iter().any(|s| s.abs() > 0.1));
    assert!(muted[101 + 72..256].iter().all(|&s| s == 0.0));
}

#[test]
fn aligned_narrow_pulses_retain_zero_mean_at_full_gain() {
    let mut synth = Bitwave::default();
    let settings = [
        param(0, "pulseA", 1.0),
        param(0, "dutyA", 0.0),
        param(0, "pulseB", 0.0),
        param(0, "triangle", 0.0),
        param(0, "volume", 1.0),
        param(0, "vibrato", 0.0),
        param(0, "width", 0.0),
        param(0, "sustain", 1.0),
        param(0, "attack", 0.0),
    ];
    let notes = std::array::from_fn::<_, 8, _>(|i| note(0, 69, i as u64 + 1));
    let wav = render(&mut synth, 128, 7200, &notes, &settings);
    // Exactly 44 cycles of A4 once all control ramps have settled.
    let held = &wav[2400..7200];
    assert!(held.iter().any(|x| *x > 0.55));
    assert!(held.iter().sum::<f32>().abs() / 4800.0 < 1e-6);
}

#[test]
fn invalid_preparation_and_unknown_controls_fail_closed() {
    let mut synth = Bitwave::default();
    assert!(synth.prepare(f64::NAN, 128).is_err());
    assert!(synth.prepare(48000.0, 0).is_err());
    let mut bad = param(0, "volume", 0.5);
    bad.parameter_index = u32::MAX;
    for event in [bad, param(0, "attack", f64::NAN)] {
        assert!(synth
            .process(&mut ProcessBlock {
                frames: 16,
                sample_rate: 48000.0,
                inputs: &[],
                outputs: &mut [&mut [0.0; 16], &mut [0.0; 16]],
                sidechain: None,
                notes: &[],
                parameters: &[event],
                transport: None,
            })
            .is_err());
    }
}
