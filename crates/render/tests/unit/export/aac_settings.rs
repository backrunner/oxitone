use super::*;
use crate::export::aac_macos_sink::AacMacOsExportSink;
use oxitone_core::wire::AudioExportFormat;

fn range(m_minimum: f64, m_maximum: f64) -> AudioValueRange {
    AudioValueRange {
        m_minimum,
        m_maximum,
    }
}

#[test]
fn list_lengths_are_checked_before_and_after_the_ffi_call() {
    let size = size_of::<AudioValueRange>() as u32;
    assert_eq!(range_count(0, size), None);
    assert_eq!(range_count(size + 1, size + 1), None);
    assert_eq!(range_count(size - 1, size), None);
    assert_eq!(range_count(2 * size, size), None);
    assert_eq!(range_count(size, size * 2), Some(1));
}

#[test]
fn real_integer_targets_only_and_first_equal_candidate_wins() {
    let rates = [range(16_000.0, 32_000.0), range(48_000.0, 48_000.0)];
    assert_eq!(nearest(&rates, 8_000), Some(16_000));
    assert_eq!(nearest(&rates, 24_000), Some(24_000));
    assert_eq!(nearest(&rates, 40_000), Some(32_000));
    assert_eq!(nearest(&rates, 41_000), Some(48_000));
    assert_eq!(nearest(&rates, 320_000), Some(48_000));
    assert_eq!(nearest(&[range(8_000.2, 9_999.8)], 8_000), Some(8_001));
    assert_eq!(nearest(&[], 64_000), None);
    for invalid in [
        range(f64::NAN, 32_000.0),
        range(1.0, f64::INFINITY),
        range(0.0, 0.0),
        range(32_000.0, 16_000.0),
        range(1.0, 1e20),
        range(8_000.2, 8_000.8),
    ] {
        assert_eq!(nearest(&[rates[0], invalid], 32_000), None);
    }
}

#[test]
fn silent_encoder_substitution_is_an_error() {
    let path = Path::new("mix.m4a");
    assert!(verify(path, 192_000, 1, 192_000, 64).is_ok());
    assert!(verify(path, 192_000, 1, 192_000, 96).is_ok());
    for (mode, actual, quality) in [
        (0, 192_000, 64),
        (1, 128_000, 64),
        (1, 192_000, 32),
        (1, 192_000, 128),
    ] {
        assert!(verify(path, 192_000, mode, actual, quality).is_err());
    }
}

#[test]
fn actual_aac_encoder_accepts_resolved_targets_at_every_supported_clock() {
    let tmp = tempfile::tempdir().unwrap();
    for format in [AudioExportFormat::M4a, AudioExportFormat::Aac] {
        let path = tmp.path().join(format!(
            "master.{}",
            crate::export::format_extension(format)
        ));
        for rate in [
            8_000, 11_025, 12_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000,
        ] {
            for requested in [Some(8), None, Some(320)] {
                let mut sink = AacMacOsExportSink::create(&path, format, rate, requested).unwrap();
                assert!((8_000..=320_000).contains(&sink.target_bps));
                if rate >= 44_100 && requested != Some(8) {
                    assert_eq!(sink.target_bps, requested.unwrap_or(192) * 1000);
                }
                if rate == 8_000 {
                    assert!(sink.target_bps < 192_000);
                }
                sink.write_block(&[0.125; 1025], &[-0.25; 1025]).unwrap();
                assert_eq!(sink.finish().unwrap(), 1025);
                assert!(path.metadata().unwrap().len() > 0);
            }
        }
    }
}
