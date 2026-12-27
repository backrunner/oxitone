use oxitone_core::error::codes;
use oxitone_core::wire::SampleFormat;

use crate::fixtures::{build_aiff, build_wav, sample_ref_for, sine_interleaved};
use crate::{decode_asset, decode_bytes, ChannelLayoutAction, SAMPLE_FORMAT_UNSUPPORTED};

fn assert_close(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, got {actual} (tolerance {tolerance})"
    );
}

#[test]
fn wav_pcm16_stereo_roundtrip() {
    let samples = sine_interleaved(128, 2, 44100, 440.0);
    let bytes = build_wav(2, 44100, 16, false, &samples, None);
    let decoded = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
    assert_eq!(decoded.sample_rate, 44100);
    assert_eq!(decoded.channels.len(), 2);
    assert_eq!(decoded.frames(), 128);
    assert_eq!(decoded.metadata.source_bit_depth, Some(16));
    assert_eq!(
        decoded.metadata.channel_layout_action,
        ChannelLayoutAction::Kept
    );
    for ch in 0..2 {
        for i in 0..128 {
            assert_close(
                decoded.channels[ch][i],
                samples[i * 2 + ch],
                1.0 / 32768.0 + 1e-7,
            );
        }
    }
}

#[test]
fn wav_pcm_depths_roundtrip() {
    let samples = sine_interleaved(64, 1, 48000, 220.0);
    let cases: [(u16, f32); 3] = [(8, 1.0 / 128.0), (24, 1.0 / 8_388_608.0), (32, 1e-6)];
    for (bits, tolerance) in cases {
        let bytes = build_wav(1, 48000, bits, false, &samples, None);
        let decoded = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
        assert_eq!(decoded.metadata.source_bit_depth, Some(bits as u8));
        for (i, &expected) in samples.iter().enumerate() {
            assert_close(decoded.channels[0][i], expected, tolerance + 1e-6);
        }
    }
}

#[test]
fn wav_float32_and_float64_roundtrip() {
    let samples = sine_interleaved(64, 1, 44100, 330.0);
    for bits in [32u16, 64] {
        let bytes = build_wav(1, 44100, bits, true, &samples, None);
        let decoded = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
        assert_eq!(decoded.metadata.source_bit_depth, Some(bits as u8));
        for (i, &expected) in samples.iter().enumerate() {
            assert_close(decoded.channels[0][i], expected, 1e-6);
        }
    }
}

#[test]
fn wav_smpl_loop_points() {
    let samples = sine_interleaved(512, 1, 44100, 440.0);
    let bytes = build_wav(1, 44100, 16, false, &samples, Some((64, 320)));
    let decoded = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
    let lp = decoded.loop_points.expect("loop points");
    assert_eq!(lp.start_frame, 64);
    assert_eq!(lp.end_frame, 320);
}

#[test]
fn wav_multichannel_downmixes_to_stereo() {
    let frames = 32;
    let mut samples = vec![0.0f32; frames * 4];
    for i in 0..frames {
        samples[i * 4] = 0.5; // L
        samples[i * 4 + 1] = -0.5; // R
        samples[i * 4 + 2] = 0.25; // C → folds into L
        samples[i * 4 + 3] = 0.25; // LFE → folds into R
    }
    let bytes = build_wav(4, 44100, 32, true, &samples, None);
    let decoded = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
    assert_eq!(decoded.channels.len(), 2);
    assert_eq!(decoded.metadata.source_channels, 4);
    assert_eq!(
        decoded.metadata.channel_layout_action,
        ChannelLayoutAction::DownmixedToStereo
    );
    let fold = 0.25 * std::f32::consts::FRAC_1_SQRT_2;
    assert_close(decoded.channels[0][0], 0.5 + fold, 1e-6);
    assert_close(decoded.channels[1][0], -0.5 + fold, 1e-6);
}

#[test]
fn wav_surround_center_and_lfe_fold_equally_to_left_and_right() {
    let fold = std::f32::consts::FRAC_1_SQRT_2;
    // 3ch (L, R, C): pure center must arrive identically on L and R.
    let bytes_3ch = build_wav(3, 48000, 32, true, &[0.0, 0.0, 0.5, 0.0, 0.0, -0.5], None);
    let dec3 = decode_bytes(&bytes_3ch, SampleFormat::Wav).unwrap();
    assert_close(dec3.channels[0][0], 0.5 * fold, 1e-6);
    assert_close(dec3.channels[1][0], 0.5 * fold, 1e-6);

    // 6ch (5.1: L, R, C, LFE, Ls, Rs): C and LFE center-fold, Ls→L, Rs→R.
    let bytes_51 = build_wav(6, 48000, 32, true, &[0.2, 0.1, 0.4, 0.2, 0.3, -0.1], None);
    let dec6 = decode_bytes(&bytes_51, SampleFormat::Wav).unwrap();
    assert_close(
        dec6.channels[0][0],
        0.2 + 0.4 * fold + 0.2 * 0.5 + 0.3 * fold,
        1e-6,
    );
    assert_close(
        dec6.channels[1][0],
        0.1 + 0.4 * fold + 0.2 * 0.5 - 0.1 * fold,
        1e-6,
    );
}

#[test]
fn wav_truncated_chunk_is_asset_unavailable() {
    let mut bytes = build_wav(
        1,
        44100,
        16,
        false,
        &sine_interleaved(16, 1, 44100, 440.0),
        None,
    );
    bytes.truncate(bytes.len() - 10);
    let err = decode_bytes(&bytes, SampleFormat::Wav).unwrap_err();
    assert_eq!(err.code, codes::ASSET_UNAVAILABLE);
}

#[test]
fn wav_accepts_unpadded_trailing_chunk_after_odd_data_chunk() {
    // 24-bit mono with 3 frames = 9-byte odd data chunk, followed directly by an unpadded INFO chunk.
    let mut bytes = build_wav(1, 44100, 24, false, &[0.25, -0.5, 0.75], None);
    // build_wav wrote a 1-byte pad after the 9-byte data chunk; replace it with an unpadded INFO chunk.
    bytes.pop();
    bytes.extend_from_slice(b"INFO");
    bytes.extend_from_slice(&4u32.to_le_bytes());
    bytes.extend_from_slice(b"test");
    let riff_size = (bytes.len() - 8) as u32;
    bytes[4..8].copy_from_slice(&riff_size.to_le_bytes());

    let decoded = decode_bytes(&bytes, SampleFormat::Wav).unwrap();
    assert_eq!(decoded.channels.len(), 1);
    assert_eq!(decoded.channels[0].len(), 3);
    assert_close(decoded.channels[0][0], 0.25, 1e-4);
    assert_close(decoded.channels[0][1], -0.5, 1e-4);
    assert_close(decoded.channels[0][2], 0.75, 1e-4);
}

#[test]
fn wav_unsupported_format_tag_is_rejected() {
    let mut bytes = build_wav(
        1,
        44100,
        16,
        false,
        &sine_interleaved(16, 1, 44100, 440.0),
        None,
    );
    bytes[20] = 6; // µ-law format tag
    let err = decode_bytes(&bytes, SampleFormat::Wav).unwrap_err();
    assert_eq!(err.code, SAMPLE_FORMAT_UNSUPPORTED);
}

#[test]
fn wav_garbage_is_rejected() {
    let err = decode_bytes(b"not audio at all", SampleFormat::Wav).unwrap_err();
    assert_eq!(err.code, SAMPLE_FORMAT_UNSUPPORTED);
}

#[test]
fn aiff_pcm16_roundtrip() {
    let samples = sine_interleaved(96, 2, 48000, 440.0);
    let bytes = build_aiff(2, 48000, 16, &samples);
    let decoded = decode_bytes(&bytes, SampleFormat::Aiff).unwrap();
    assert_eq!(decoded.sample_rate, 48000);
    assert_eq!(decoded.channels.len(), 2);
    assert_eq!(decoded.frames(), 96);
    for ch in 0..2 {
        for i in 0..96 {
            assert_close(
                decoded.channels[ch][i],
                samples[i * 2 + ch],
                1.0 / 32767.0 + 1e-7,
            );
        }
    }
}

#[test]
fn aiff_pcm24_mono_roundtrip() {
    let samples = sine_interleaved(64, 1, 44100, 110.0);
    let bytes = build_aiff(1, 44100, 24, &samples);
    let decoded = decode_bytes(&bytes, SampleFormat::Aiff).unwrap();
    assert_eq!(decoded.sample_rate, 44100);
    for (i, &expected) in samples.iter().enumerate() {
        assert_close(decoded.channels[0][i], expected, 1.0 / 8_388_607.0 + 1e-6);
    }
}

#[test]
fn extended80_roundtrip_common_rates() {
    for rate in [1, 8000, 22050, 44100, 48000, 96000, 384000, u32::MAX] {
        let mut bytes = build_aiff(1, rate, 16, &[0.5]);
        assert_eq!(
            decode_bytes(&bytes, SampleFormat::Aiff)
                .unwrap()
                .sample_rate,
            rate
        );
        bytes[37] |= 1; // A fractional clock too small to change the nearest f64.
        assert!(decode_bytes(&bytes, SampleFormat::Aiff).is_err());
    }
}

#[test]
fn aiff_wrong_magic_is_rejected() {
    let bytes = build_wav(
        1,
        44100,
        16,
        false,
        &sine_interleaved(16, 1, 44100, 440.0),
        None,
    );
    let err = decode_bytes(&bytes, SampleFormat::Aiff).unwrap_err();
    assert_eq!(err.code, SAMPLE_FORMAT_UNSUPPORTED);
}

#[test]
fn decode_asset_verifies_sha256() {
    let samples = sine_interleaved(64, 1, 44100, 440.0);
    let bytes = build_wav(1, 44100, 16, false, &samples, None);
    let reference = sample_ref_for(&bytes, SampleFormat::Wav, 44100, 1, 64);
    let decoded = decode_asset(&bytes, &reference).unwrap();
    assert_eq!(decoded.metadata.sha256, reference.sha256);
    assert_eq!(decoded.metadata.format, SampleFormat::Wav);

    let mut bad = reference.clone();
    bad.sha256 = "00".repeat(32);
    let err = decode_asset(&bytes, &bad).unwrap_err();
    assert_eq!(err.code, codes::ASSET_UNAVAILABLE);
    assert_eq!(err.path.as_deref(), Some(bad.asset_uri.as_str()));
    assert!(err.message.contains(&reference.sha256));
}

#[test]
fn compressed_garbage_is_rejected_with_stable_code() {
    let err = decode_bytes(b"definitely not flac", SampleFormat::Flac).unwrap_err();
    assert_eq!(err.code, SAMPLE_FORMAT_UNSUPPORTED);
    let err = decode_bytes(b"definitely not mp4", SampleFormat::M4a).unwrap_err();
    assert_eq!(err.code, SAMPLE_FORMAT_UNSUPPORTED);
}
