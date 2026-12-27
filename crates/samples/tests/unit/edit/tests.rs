use oxitone_core::error::codes;
use oxitone_core::wire::{FadeCurve, FadeSpec, NormalizeSpec, SampleEditSpec, SampleFormat};
use oxitone_core::Beat;

use crate::fixtures::{build_wav, sample_ref_for};
use crate::{decode_bytes, prepare, DecodedSample};

fn constant_decoded(frames: usize, value: f32, rate: u32) -> (Vec<u8>, DecodedSample) {
    let bytes = build_wav(1, rate, 32, true, &vec![value; frames], None);
    let decoded = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
    (bytes, decoded)
}

fn edits() -> SampleEditSpec {
    SampleEditSpec::default()
}

#[test]
fn trim_uses_half_open_range() {
    let (bytes, decoded) = constant_decoded(100, 0.5, 44100);
    let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 44100, 1, 100);
    let mut spec = edits();
    spec.start_frame = Some(10);
    spec.end_frame = Some(30);
    reference.edits = Some(spec);
    let prepared = prepare(&reference, &decoded, 44100).unwrap();
    assert_eq!(prepared.frames(), 20);
    assert!(prepared.channels[0].iter().all(|&s| s == 0.5));
    assert_eq!(prepared.sample_rate, 44100);
}

#[test]
fn matching_clock_preserves_float_bits_after_trim_without_editing_the_source() {
    let input = [0.125, -0.0, 1.0 / 16_777_216.0, -1.125, 0.25];
    let bytes = build_wav(1, 192_000, 32, true, &input, None);
    let decoded = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
    let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 192_000, 1, 5);
    reference.edits = Some(SampleEditSpec {
        start_frame: Some(1),
        end_frame: Some(4),
        ..edits()
    });
    let prepared = prepare(&reference, &decoded, 192_000).unwrap();
    let actual: Vec<_> = prepared.channels[0].iter().map(|x| x.to_bits()).collect();
    assert_eq!(actual, &input.map(f32::to_bits)[1..4]);
    assert_eq!(decoded.channels[0], input);
}

#[test]
fn invalid_trim_is_invalid_project() {
    let (bytes, decoded) = constant_decoded(100, 0.5, 44100);
    let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 44100, 1, 100);
    let mut spec = edits();
    spec.start_frame = Some(50);
    spec.end_frame = Some(50);
    reference.edits = Some(spec.clone());
    let err = prepare(&reference, &decoded, 44100).unwrap_err();
    assert_eq!(err.code, codes::INVALID_PROJECT);
    assert_eq!(err.path.as_deref(), Some("$.edits.startFrame"));
    spec.start_frame = Some(0);
    spec.end_frame = Some(101);
    reference.edits = Some(spec);
    assert_eq!(
        prepare(&reference, &decoded, 44100).unwrap_err().code,
        codes::INVALID_PROJECT
    );
}

#[test]
fn level_scales_and_is_range_checked() {
    let (bytes, decoded) = constant_decoded(16, 0.25, 44100);
    let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 44100, 1, 16);
    let mut spec = edits();
    spec.level = Some(2.0);
    reference.edits = Some(spec.clone());
    let prepared = prepare(&reference, &decoded, 44100).unwrap();
    assert!(prepared.channels[0].iter().all(|&s| (s - 0.5).abs() < 1e-7));
    spec.level = Some(2.5);
    reference.edits = Some(spec);
    assert_eq!(
        prepare(&reference, &decoded, 44100).unwrap_err().code,
        codes::INVALID_PROJECT
    );
}

#[test]
fn normalize_hits_target_peak_db() {
    let (bytes, decoded) = constant_decoded(32, 0.25, 44100);
    let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 44100, 1, 32);
    let mut spec = edits();
    spec.normalize = Some(NormalizeSpec { peak_db: -1.0 });
    reference.edits = Some(spec.clone());
    let prepared = prepare(&reference, &decoded, 44100).unwrap();
    let expected = 10f64.powf(-1.0 / 20.0) as f32;
    assert!(prepared.channels[0]
        .iter()
        .all(|&s| (s - expected).abs() < 1e-6));

    spec.normalize = Some(NormalizeSpec { peak_db: 0.5 });
    reference.edits = Some(spec);
    let err = prepare(&reference, &decoded, 44100).unwrap_err();
    assert_eq!(err.code, codes::INVALID_PROJECT);
}

#[test]
fn fade_curves_have_expected_shape() {
    let frames = 20;
    for (curve, mid_gain) in [
        (FadeCurve::Linear, 0.5f32),
        (
            FadeCurve::EqualPower,
            (std::f64::consts::FRAC_PI_4).sin() as f32,
        ),
        (FadeCurve::Exponential, 0.25),
    ] {
        let (bytes, decoded) = constant_decoded(frames, 1.0, 44100);
        let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 44100, 1, frames as u64);
        let mut spec = edits();
        spec.fade_in = Some(FadeSpec {
            length_frames: 10,
            curve: Some(curve),
        });
        spec.fade_out = Some(FadeSpec {
            length_frames: 10,
            curve: Some(curve),
        });
        reference.edits = Some(spec);
        let prepared = prepare(&reference, &decoded, 44100).unwrap();
        let plane = &prepared.channels[0];
        assert_eq!(plane[0], 0.0, "fade-in starts at zero ({curve:?})");
        assert!((plane[5] - mid_gain).abs() < 1e-6, "{curve:?} fade-in mid");
        assert!(
            (plane[frames - 1]).abs() < 1e-7,
            "{curve:?} fade-out ends at zero"
        );
        assert!(
            (plane[frames - 6] - mid_gain).abs() < 1e-6,
            "{curve:?} fade-out mid"
        );
    }
}

#[test]
fn fade_defaults_to_linear_curve() {
    let (bytes, decoded) = constant_decoded(20, 1.0, 44100);
    let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 44100, 1, 20);
    let mut spec = edits();
    spec.fade_in = Some(FadeSpec {
        length_frames: 10,
        curve: None,
    });
    reference.edits = Some(spec);
    let prepared = prepare(&reference, &decoded, 44100).unwrap();
    assert!((prepared.channels[0][5] - 0.5).abs() < 1e-6);
}

#[test]
fn src_converts_rate_and_frame_count() {
    let (bytes, decoded) = constant_decoded(4800, 0.5, 48000);
    let reference = sample_ref_for(&bytes, SampleFormat::Wav, 48000, 1, 4800);
    let prepared = prepare(&reference, &decoded, 44100).unwrap();
    assert_eq!(prepared.sample_rate, 44100);
    assert_eq!(prepared.frames(), 4410);
    let mid = &prepared.channels[0][100..4310];
    assert!(mid.iter().all(|&s| (s - 0.5).abs() < 0.01));
}

#[test]
fn loop_points_remap_through_trim_and_src() {
    let frames = 4800;
    let samples: Vec<f32> = (0..frames)
        .map(|i| (i as f32 / frames as f32) - 0.5)
        .collect();
    let bytes = build_wav(1, 48000, 32, true, &samples, Some((1200, 3600)));
    let decoded = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
    assert!(decoded.loop_points.is_some());

    let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 48000, 1, 4800);
    let prepared = prepare(&reference, &decoded, 44100).unwrap();
    let lp = prepared.loop_points.unwrap();
    assert_eq!(lp.start_frame, 1103); // 1200 * 44100/48000 rounded
    assert_eq!(lp.end_frame, 3308);

    let mut spec = edits();
    spec.start_frame = Some(1200);
    spec.end_frame = Some(3600);
    reference.edits = Some(spec);
    let prepared = prepare(&reference, &decoded, 44100).unwrap();
    let lp = prepared.loop_points.unwrap();
    assert_eq!(lp.start_frame, 0);
    assert_eq!(lp.end_frame, 2205);

    let mut spec = edits();
    spec.start_frame = Some(3600);
    spec.end_frame = Some(4800);
    reference.edits = Some(spec);
    let prepared = prepare(&reference, &decoded, 44100).unwrap();
    assert!(
        prepared.loop_points.is_none(),
        "loop fully trimmed must drop"
    );
}

#[test]
fn musical_length_beats_passes_through() {
    let (bytes, decoded) = constant_decoded(16, 0.5, 44100);
    let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 44100, 1, 16);
    reference.musical_length_beats = Some(Beat::new(4, 1).unwrap());
    let prepared = prepare(&reference, &decoded, 44100).unwrap();
    assert_eq!(
        prepared.musical_length_beats,
        Some(Beat::new(4, 1).unwrap())
    );
}

#[test]
fn remove_dc_centers_channel_mean_to_zero() {
    let n = 4096usize;
    let samples: Vec<f32> = (0..n)
        .map(|i| 0.08 + 0.5 * (core::f32::consts::TAU * 4.0 * i as f32 / n as f32).sin())
        .collect();
    let bytes = build_wav(1, 48000, 32, true, &samples, None);
    let decoded = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
    let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 48000, 1, n as u64);
    let mut spec = edits();
    spec.remove_dc = Some(true);
    reference.edits = Some(spec);
    let prepared = prepare(&reference, &decoded, 48000).unwrap();
    let mean: f64 = prepared.channels[0]
        .iter()
        .map(|&s| f64::from(s))
        .sum::<f64>()
        / n as f64;
    assert!(mean.abs() < 1e-6, "DC residual {mean}");
}

#[test]
fn declip_reconstructs_clipped_flat_tops_smoothly() {
    let n = 256usize;
    let samples: Vec<f32> = (0..n)
        .map(|i| {
            let s = 1.25 * (core::f32::consts::TAU * 2.0 * i as f32 / n as f32).sin();
            s.clamp(-1.0, 1.0)
        })
        .collect();
    let bytes = build_wav(1, 48000, 32, true, &samples, None);
    let decoded = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
    let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 48000, 1, n as u64);
    let mut spec = edits();
    spec.declip = Some(true);
    spec.normalize = Some(NormalizeSpec { peak_db: -1.0 });
    reference.edits = Some(spec);
    let prepared = prepare(&reference, &decoded, 48000).unwrap();
    let ch = &prepared.channels[0];
    let peak = ch.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
    let target = 10f32.powf(-1.0 / 20.0);
    assert!((peak - target).abs() < 1e-3, "peak {peak} vs {target}");
    // No flat-top runs of >= 3 equal peak samples remain.
    let max_flat = ch
        .windows(3)
        .filter(|w| (w[0] - w[1]).abs() < 1e-6 && (w[1] - w[2]).abs() < 1e-6 && w[0].abs() > 0.5)
        .count();
    assert_eq!(max_flat, 0, "flat-top clipping should be restored");
}

#[test]
fn normalization_handles_tiny_samples_and_edits_reject_overflow() {
    let (bytes, mut decoded) = constant_decoded(2, 0., 48_000);
    decoded.channels[0] = vec![f32::from_bits(128), 0.];
    let mut reference = sample_ref_for(&bytes, SampleFormat::Wav, 48_000, 1, 2);
    let mut spec = edits();
    spec.normalize = Some(NormalizeSpec { peak_db: 0. });
    reference.edits = Some(spec);
    assert_eq!(
        prepare(&reference, &decoded, 48_000).unwrap().channels[0],
        [1., 0.]
    );
    decoded.channels[0][0] = f32::MAX;
    let mut spec = edits();
    spec.level = Some(2.);
    reference.edits = Some(spec);
    assert!(prepare(&reference, &decoded, 48_000).is_err());
}
