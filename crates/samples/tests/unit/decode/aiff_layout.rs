use crate::fixtures::build_aiff;
use crate::{decode_bytes, ChannelLayoutAction, SAMPLE_FORMAT_UNSUPPORTED};
use oxitone_core::wire::SampleFormat;

fn fixture(count: u16, tag: u32, bitmap: u32, labels: &[u32]) -> Vec<u8> {
    // One 0.5 impulse per input channel, each on a different frame.
    let mut pcm = vec![0.; usize::from(count).pow(2)];
    for i in 0..usize::from(count) {
        pcm[i * (usize::from(count) + 1)] = 0.5;
    }
    let mut bytes = build_aiff(count, 48_000, 24, &pcm);
    let mut body = tag.to_be_bytes().to_vec();
    body.extend(bitmap.to_be_bytes());
    body.extend((labels.len() as u32).to_be_bytes());
    for label in labels {
        body.extend(label.to_be_bytes());
        body.extend([0; 16]);
    }
    bytes.extend(b"CHAN");
    bytes.extend((body.len() as u32).to_be_bytes());
    bytes.extend(body);
    let size = (bytes.len() - 8) as u32;
    bytes[4..8].copy_from_slice(&size.to_be_bytes());
    bytes
}

fn check(bytes: &[u8], expected: &[[f32; 2]]) {
    let sample = decode_bytes(bytes, SampleFormat::Aiff).unwrap();
    assert_eq!(sample.metadata.source_channels as usize, expected.len());
    assert_eq!(
        sample.metadata.channel_layout_action,
        ChannelLayoutAction::DownmixedToStereo
    );
    for (i, &[left, right]) in expected.iter().enumerate() {
        assert_eq!(sample.channels[0][i], left);
        assert_eq!(sample.channels[1][i], right);
    }
}

#[test]
fn tagged_layout_distinguishes_lfe_and_rear_center() {
    let center = [0.5 * std::f32::consts::FRAC_1_SQRT_2; 2];
    let l = [0.5, 0.];
    let r = [0., 0.5];
    let sub = [0.25; 2];
    let ls = [center[0], 0.];
    let rs = [0., center[0]];
    check(&fixture(3, 1 << 16, 7 << 24, &[]), &[ls, center, rs]);
    check(&fixture(3, (133 << 16) | 3, 0, &[]), &[l, r, sub]);
    check(
        &fixture(4, (115 << 16) | 4, 0, &[]),
        &[l, r, center, center],
    );
    check(
        &fixture(6, (124 << 16) | 6, 0, &[]),
        &[center, l, r, ls, rs, sub],
    );
    check(
        &fixture(7, 1 << 16, 0x70f, &[]),
        &[l, r, center, sub, center, ls, rs],
    );
    check(&fixture(5, 0, 0, &[4, 33, 1, 2, 34]), &[sub, ls, l, r, rs]);
}

#[test]
fn bad_layout_does_not_silently_fall_back_to_channel_count() {
    for bytes in [
        fixture(3, 1 << 16, 0x03, &[]),
        fixture(3, (133 << 16) | 4, 0, &[]),
        fixture(4, (133 << 16) | 4, 0, &[]),
        fixture(4, (107 << 16) | 4, 0, &[]),
        fixture(3, 0, 0, &[1, 2, 100]),
        fixture(3, 0, 0, &[1, 2]),
    ] {
        let error = decode_bytes(&bytes, SampleFormat::Aiff).unwrap_err();
        assert_eq!(error.code, SAMPLE_FORMAT_UNSUPPORTED);
    }
}
