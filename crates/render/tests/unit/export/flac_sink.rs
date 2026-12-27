use std::io::Cursor;

use super::*;
use crate::wav::{WavBitDepth, WavWriter};
use oxitone_core::wire::SampleFormat;
use oxitone_samples::decode_bytes;

fn check_stream(rate: u32, bits: u8, seed: Option<u64>, level: u8, block: usize) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("master.flac");
    let mut flac = FlacExportSink::create(&path, rate, bits, level, seed).unwrap();
    let depth = if bits == 16 {
        WavBitDepth::Pcm16
    } else {
        WavBitDepth::Pcm24
    };
    let mut wav =
        WavWriter::from_writer(Cursor::new(Vec::new()), &path, rate, depth, seed, block).unwrap();
    // Two complete frames and a one-sample tail. Include both rails, quiet
    // content, and a different signal on each channel for decorrelation.
    let n = 2 * BLOCK_FRAMES + 1;
    let mut left: Vec<_> = (0..n).map(|i| (i as f32 * 0.219).sin() * 1.1).collect();
    let mut right: Vec<_> = (0..n).map(|i| (i as f32 * 1.782).cos() * 0.88).collect();
    right[8..67].fill(2.0_f32.powi(-23));
    left[n - 1] = -1.0;
    right[n - 1] = 1.0;
    for (l, r) in left.chunks(block).zip(right.chunks(block)) {
        flac.write_block(l, r).unwrap();
        wav.write_block(l, r).unwrap();
        assert!(flac.pending.len() < BLOCK_FRAMES * 2);
    }
    assert!(!path.exists());
    assert_eq!(flac.finish().unwrap(), n as u64);
    let bytes = std::fs::read(path).unwrap();
    let (info, pcm) = rusty_flac::decode_verified(&bytes).unwrap();
    assert_eq!(info.sample_rate, rate);
    assert_eq!(info.total_samples, n as u64);
    assert_eq!(info.bits_per_sample, u32::from(bits));
    assert_ne!(info.md5, [0; 16]);
    let reference =
        decode_bytes(&wav.into_inner().unwrap().into_inner(), SampleFormat::Wav).unwrap();
    let lsb = TpdfDither::lsb(bits);
    assert_eq!(pcm.len(), 2);
    for (ch, expected) in pcm.iter().zip(reference.channels) {
        assert_eq!(ch.len(), expected.len());
        for (&v, sample) in ch.iter().zip(expected) {
            assert_eq!(v as f32 * lsb, sample);
        }
    }
    bytes
}

#[test]
fn high_rate_flac_matches_integer_wav_at_every_compression_level() {
    let rates = [
        44_100, 96_000, 176_400, 192_000, 352_800, 384_000, 47_999, 96_001, 123_457,
    ];
    for (level, rate) in rates.into_iter().enumerate() {
        for bits in [16, 24] {
            check_stream(rate, bits, None, level as u8, 128);
            check_stream(rate, bits, Some(42), level as u8, 257);
        }
    }
}

#[test]
fn flac_bytes_are_independent_of_caller_block_size() {
    let whole = check_stream(192_000, 24, Some(7), 5, 16384);
    assert_eq!(whole, check_stream(192_000, 24, Some(7), 5, 31));
}

#[test]
fn invalid_flac_output_keeps_the_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("keep.flac");
    std::fs::write(&path, b"previous").unwrap();
    for (rate, bits, level) in [
        (0, 24, 5),
        (1 << 20, 24, 5),
        (48_000, 32, 5),
        (48_000, 16, 9),
    ] {
        assert!(FlacExportSink::create(&path, rate, bits, level, None).is_err());
    }
    {
        let mut sink = FlacExportSink::create(&path, 192_000, 24, 5, None).unwrap();
        assert!(sink.write_block(&[1.0], &[]).is_err());
        assert!(sink.write_block(&[f32::NAN], &[0.]).is_err());
        sink.total_frames = MAX_FRAMES;
        assert!(sink.write_block(&[1.], &[0.]).is_err());
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"previous");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
