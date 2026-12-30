use super::{resolve_target_sample_rate, RateAdapter};
use oxitone_core::wire::AudioExportFormat::*;
use oxitone_core::wire::ResampleQuality;
use oxitone_samples::resample::resample_channel_with_quality;

#[test]
fn file_adapter_matches_sample_preparation_for_each_tier_including_the_tail() {
    let input: Vec<f32> = (0..4097)
        .map(|i| (f64::from(i) * 1.524).sin() as f32 * 0.25)
        .collect();
    for quality in [
        ResampleQuality::Sinc64,
        ResampleQuality::Sinc256,
        ResampleQuality::Sinc512,
    ] {
        for (from, to) in [(96_000, 48_000), (11_000, 11_025), (48_000, 48_000)] {
            let expected = resample_channel_with_quality(&input, from, to, quality);
            let mut adapter = RateAdapter::new(from, to, 64, quality);
            let mut output = Vec::new();
            let mut collect = |left: &[f32], right: &[f32]| {
                assert_eq!(left.len(), right.len());
                assert!(right.iter().all(|&v| v == 0.0));
                output.extend_from_slice(left);
                Ok(())
            };
            for chunk in input.chunks(61) {
                adapter
                    .process_block(chunk, &[0.0; 61][..chunk.len()], &mut collect)
                    .unwrap();
            }
            adapter.finish(collect).unwrap();
            assert_eq!(output.len(), expected.len());
            let peak_error = output
                .iter()
                .zip(expected)
                .map(|(a, b)| (a - b).abs())
                .fold(0., f32::max);
            assert!(peak_error < 1e-6, "{from}→{to} {quality:?}: {peak_error}");
        }
    }
}

#[test]
fn only_lossy_outputs_adapt_to_encoder_clocks() {
    for (rate, mpeg, vorbis) in [
        (8_000, 8_000, 8_000),
        (11_000, 11_025, 11_000),
        (44_100, 44_100, 44_100),
        (47_999, 48_000, 47_999),
        (48_000, 48_000, 48_000),
        (88_200, 44_100, 88_200),
        (96_000, 48_000, 96_000),
        (176_400, 44_100, 176_400),
        (192_000, 48_000, 192_000),
        (192_001, 48_000, 192_000),
        (352_800, 44_100, 176_400),
        (384_000, 48_000, 192_000),
    ] {
        for lossless in [Wav, Flac] {
            assert_eq!(resolve_target_sample_rate(lossless, rate), rate);
        }
        for format in [Mp3, M4a, Aac] {
            assert_eq!(resolve_target_sample_rate(format, rate), mpeg);
        }
        assert_eq!(resolve_target_sample_rate(Ogg, rate), vorbis);
    }
}
