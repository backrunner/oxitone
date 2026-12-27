use super::*;
use crate::decode_bytes;

// Reference libFLAC, 16 frames, 96 kHz stereo PCM32. L[i] = 1500000021 + 12345*i,
// R[i] = L[i] - 3500000001. The constant side subframe needs all 33 bits.
// A 32-bit-only reader returned the left signal in both channels.
const WIDE_SIDE: &[u8] = &[
    0x66, 0x4c, 0x61, 0x43, 0x80, 0x00, 0x00, 0x22, 0x10, 0x00, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x17, 0x70, 0x03, 0xf0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xf8, 0x6b, 0x8e, 0x00, 0x0f,
    0x6a, 0x14, 0x59, 0x68, 0x2f, 0x15, 0x59, 0x68, 0x5f, 0x4e, 0x00, 0x3f, 0xff, 0x00, 0x68, 0x4e,
    0xe1, 0x80, 0x80, 0x91, 0x03,
];

#[test]
fn decodes_33_bit_stereo_difference_before_rounding() {
    let audio = decode_bytes(WIDE_SIDE, SampleFormat::Flac).unwrap();
    assert_eq!(audio.metadata.source_bit_depth, Some(32));
    assert_eq!(audio.sample_rate, 96_000);
    assert_eq!(audio.frames(), 16);
    for i in 0..16 {
        let l = 1_500_000_021i64 + 12_345 * i;
        let r = l - 3_500_000_001;
        assert_eq!(audio.channels[0][i as usize], l as f32 / 2_147_483_648.);
        assert_eq!(audio.channels[1][i as usize], r as f32 / 2_147_483_648.);
    }
}

#[test]
fn rejects_damaged_frames_and_mismatched_total() {
    for byte in [25, 26, 68] {
        let mut bytes = WIDE_SIDE.to_vec();
        bytes[byte] ^= 1;
        let error = decode_bytes(&bytes, SampleFormat::Flac).unwrap_err();
        assert_eq!(error.code, codes::ASSET_UNAVAILABLE);
    }
}

fn flac_with_comment(tag: &str, samples: &[Vec<i32>]) -> Vec<u8> {
    let mut encoder = rusty_flac::Encoder::new(48_000, samples.len() as u32, 24).unwrap();
    let channels: Vec<_> = samples.iter().map(Vec::as_slice).collect();
    encoder.push_planar(&channels).unwrap();
    let bytes = encoder.finish();
    let mut output = bytes[..42].to_vec();
    output[4] &= 0x7f;
    let mut block = Vec::from([0u8; 4]);
    block.extend_from_slice(&1u32.to_le_bytes());
    block.extend_from_slice(&(tag.len() as u32).to_le_bytes());
    block.extend_from_slice(tag.as_bytes());
    let flags = (bytes[4] & 0x80) | 4;
    output.extend_from_slice(&[flags, 0, 0, block.len() as u8]);
    output.extend_from_slice(&block);
    output.extend_from_slice(&bytes[42..]);
    output
}

#[test]
fn folds_standard_rear_center_and_tagged_lfe_in_speaker_order() {
    let mut seven = vec![vec![0; 32]; 7];
    seven[4][0] = 1 << 22;
    seven[5][1] = 1 << 22;
    seven[6][2] = 1 << 22;
    let bytes = flac_with_comment("NAME=seven", &seven);
    let pcm = decode_bytes(&bytes, SampleFormat::Flac).unwrap();
    let rear = 0.5 * std::f32::consts::FRAC_1_SQRT_2;
    assert_eq!(&pcm.channels[0][..3], &[rear, rear, 0.0]);
    assert_eq!(&pcm.channels[1][..3], &[rear, 0.0, rear]);

    let three = [vec![0; 32], vec![0; 32], vec![1 << 22; 32]];
    let bytes = flac_with_comment("waveformatextensible_channel_mask=0xB", &three);
    let pcm = decode_bytes(&bytes, SampleFormat::Flac).unwrap();
    assert_eq!(pcm.channels, [vec![0.25; 32], vec![0.25; 32]]);
    let bad = flac_with_comment("WAVEFORMATEXTENSIBLE_CHANNEL_MASK=0x3", &three);
    assert!(decode_bytes(&bad, SampleFormat::Flac).is_err());
}

#[test]
fn limit_applies_to_declared_and_streaming_flac_totals() {
    let expected = 16 * 2 * size_of::<f32>();
    let mut unknown = WIDE_SIDE.to_vec();
    unknown[25] = 0; // Zero STREAMINFO total, known only after decoding.
    for bytes in [WIDE_SIDE, &unknown] {
        let err =
            crate::decode_bytes_with_limit(bytes, SampleFormat::Flac, expected - 1).unwrap_err();
        assert_eq!(err.code, codes::BUDGET_EXCEEDED);
        let decoded = crate::decode_bytes_with_limit(bytes, SampleFormat::Flac, expected).unwrap();
        assert_eq!(decoded.frames(), 16);
    }
}
