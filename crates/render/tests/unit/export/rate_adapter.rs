use super::resolve_target_sample_rate;
use oxitone_core::wire::AudioExportFormat::*;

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
