//! Hand-written code words exercise precision independently of fixture quantization.
use super::*;
use crate::fixtures::{build_aiff, build_wav};

fn extensible(mut bytes: Vec<u8>, valid: u16, mask: u32) -> Vec<u8> {
    let tag = [bytes[20], bytes[21]];
    let mut extension = vec![22, 0];
    extension.extend_from_slice(&valid.to_le_bytes());
    extension.extend_from_slice(&mask.to_le_bytes());
    extension.extend_from_slice(&tag);
    extension.extend_from_slice(&[0, 0, 0, 0, 16, 0, 128, 0, 0, 170, 0, 56, 155, 113]);
    bytes.splice(36..36, extension);
    bytes[20..22].copy_from_slice(&0xfffeu16.to_le_bytes());
    bytes[16..20].copy_from_slice(&40u32.to_le_bytes());
    let size = (bytes.len() - 8) as u32;
    bytes[4..8].copy_from_slice(&size.to_le_bytes());
    bytes
}

#[test]
fn padded_pcm_uses_only_declared_most_significant_bits() {
    for (bits, width) in [(12u16, 16u16), (20, 24), (24, 32)] {
        let stride = usize::from(width / 8);
        let mut wav = build_wav(1, 96_000, width, false, &[0.; 2], None);
        let mut aiff = build_aiff(1, 96_000, width, &[0.; 2]);
        let pad = width - bits;
        let codes = [(1i32 << pad) - 1, -1];
        for (i, code) in codes.iter().enumerate() {
            let a = 44 + i * stride;
            wav[a..a + stride].copy_from_slice(&code.to_le_bytes()[..stride]);
            let b = 54 + i * stride;
            aiff[b..b + stride].copy_from_slice(&code.to_be_bytes()[4 - stride..]);
        }
        let expected = [0., -2.0f32.powi(1 - i32::from(bits))];
        let ext = extensible(wav.clone(), bits, 4);
        let decoded = decode_bytes(&ext, SampleFormat::Wav).unwrap();
        assert_eq!(decoded.metadata.source_bit_depth, Some(bits as u8));
        assert_eq!(decoded.channels[0], expected);
        if bits != 24 {
            wav[34..36].copy_from_slice(&bits.to_le_bytes());
            aiff[26..28].copy_from_slice(&bits.to_be_bytes());
            assert_eq!(
                decode_bytes(&wav, SampleFormat::Wav).unwrap().channels[0],
                expected
            );
            assert_eq!(
                decode_bytes(&aiff, SampleFormat::Aiff).unwrap().channels[0],
                expected
            );
        }
    }
}

#[test]
fn float_input_preserves_headroom_and_low_level_detail() {
    let inputs = [1.625f64, -1.25, 2.0f64.powi(-34), -2.0f64.powi(-52)];
    for bits in [32, 64] {
        let mut wav = build_wav(1, 192_000, bits, true, &[0.; 4], None);
        let mut aifc = build_aiff(1, 192_000, 32, &[0.; 4]);
        aifc[8..12].copy_from_slice(b"AIFC");
        aifc[16..20].copy_from_slice(&24u32.to_be_bytes());
        aifc[26..28].copy_from_slice(&bits.to_be_bytes());
        aifc.splice(
            38..38,
            if bits == 32 {
                *b"FL32\0\0"
            } else {
                *b"fl64\0\0"
            },
        );
        aifc.truncate(60);
        for (i, value) in inputs.iter().enumerate() {
            if bits == 32 {
                wav[44 + i * 4..48 + i * 4].copy_from_slice(&(*value as f32).to_le_bytes());
                aifc.extend_from_slice(&(*value as f32).to_be_bytes());
            } else {
                wav[44 + i * 8..52 + i * 8].copy_from_slice(&value.to_le_bytes());
                aifc.extend_from_slice(&value.to_be_bytes());
            }
        }
        let len = aifc.len() as u32;
        aifc[4..8].copy_from_slice(&(len - 8).to_be_bytes());
        aifc[48..52].copy_from_slice(&(len - 52).to_be_bytes());
        for (format, bytes) in [(SampleFormat::Wav, wav), (SampleFormat::Aiff, aifc)] {
            let decoded = decode_bytes(&bytes, format).unwrap();
            assert_eq!(decoded.channels[0], inputs.map(|v| v as f32));
            assert_eq!(decoded.sample_rate, 192_000);
            assert_eq!(decoded.metadata.source_bit_depth, Some(bits as u8));
        }
    }
}

#[test]
fn mask_distinguishes_front_center_and_lfe_from_a_surround_pair() {
    let bytes = build_wav(4, 48_000, 32, true, &[0., 0., 1., 0., 0., 0., 0., 1.], None);
    let folded = decode_bytes(&extensible(bytes.clone(), 32, 15), SampleFormat::Wav).unwrap();
    assert_eq!(folded.channels[0], [std::f32::consts::FRAC_1_SQRT_2, 0.5]);
    assert_eq!(folded.channels[1], folded.channels[0]);
    assert!(decode_bytes(&extensible(bytes.clone(), 32, 3), SampleFormat::Wav).is_err());
    assert!(decode_bytes(&extensible(bytes, 24, 15), SampleFormat::Wav).is_err());
}

#[test]
fn rejects_partial_frames_inconsistent_stride_and_truncated_comm() {
    let mut wav = build_wav(2, 48_000, 16, false, &[0.; 4], None);
    wav[32..34].copy_from_slice(&2u16.to_le_bytes());
    assert!(decode_bytes(&wav, SampleFormat::Wav).is_err());
    wav[32..34].copy_from_slice(&4u16.to_le_bytes());
    wav[40..44].copy_from_slice(&7u32.to_le_bytes());
    assert!(decode_bytes(&wav, SampleFormat::Wav).is_err());
    let mut aiff = build_aiff(1, 48_000, 16, &[0.; 5]);
    aiff[22..26].copy_from_slice(&6u32.to_be_bytes());
    assert!(decode_bytes(&aiff, SampleFormat::Aiff).is_err());
    aiff[22..26].copy_from_slice(&5u32.to_be_bytes());
    aiff[28..30].copy_from_slice(&16380u16.to_be_bytes());
    assert!(decode_bytes(&aiff, SampleFormat::Aiff).is_err());
}

#[test]
fn downmix_rejects_overflow_but_preserves_cancellation() {
    let mut wav = build_wav(6, 48_000, 32, true, &[0.; 6], None);
    for (i, value) in [1., 0., 2f32.powi(-30), -2., 0., 0.]
        .into_iter()
        .enumerate()
    {
        wav[44 + 4 * i..48 + 4 * i].copy_from_slice(&value.to_le_bytes());
    }
    let result = decode_bytes(&wav, SampleFormat::Wav).unwrap();
    assert_eq!(
        result.channels[0][0],
        2f32.powi(-30) * std::f32::consts::FRAC_1_SQRT_2
    );
    for part in wav[44..].as_chunks_mut::<4>().0 {
        part.copy_from_slice(&f32::MAX.to_le_bytes());
    }
    assert!(decode_bytes(&wav, SampleFormat::Wav).is_err());
}

#[test]
fn decode_budget_counts_original_and_stereo_planes_together() {
    let values = [0.5; 24];
    for (format, bytes) in [
        (
            SampleFormat::Wav,
            build_wav(6, 48000, 24, false, &values, None),
        ),
        (SampleFormat::Aiff, build_aiff(6, 48000, 24, &values)),
    ] {
        let required = 4 * (6 + 2) * size_of::<f32>();
        let err = decode_bytes_with_limit(&bytes, format, required - 1).unwrap_err();
        assert_eq!(err.code, codes::BUDGET_EXCEEDED);
        assert_eq!(
            decode_bytes_with_limit(&bytes, format, required)
                .unwrap()
                .frames(),
            4
        );
    }
}
