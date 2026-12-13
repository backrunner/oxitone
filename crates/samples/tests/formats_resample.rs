//! Regression tests for bit-depth promotion, low-rate sinc upsampling, and sample inspection.

use std::time::{SystemTime, UNIX_EPOCH};

use oxitone_core::wire::{InspectSampleRequest, ResampleQuality, SampleFormat, SampleRef};
use oxitone_core::{Beat, PROTOCOL_VERSION};
use oxitone_samples::{decode_bytes, inspect_sample, prepare_with_quality};
use sha2::{Digest, Sha256};

fn sine_interleaved(frames: usize, channels: usize, rate: u32, freq: f64) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * channels);
    for i in 0..frames {
        let s = (std::f64::consts::TAU * freq * i as f64 / f64::from(rate)).sin() as f32 * 0.5;
        for _ in 0..channels {
            out.push(s);
        }
    }
    out
}

fn push_chunk(dst: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    dst.extend_from_slice(tag);
    dst.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    dst.extend_from_slice(payload);
    if !payload.len().is_multiple_of(2) {
        dst.push(0);
    }
}

fn build_wav(
    channels: u16,
    sample_rate: u32,
    bits: u16,
    samples: &[f32],
    loop_points: Option<(u32, u32)>,
) -> Vec<u8> {
    let bytes_per = (bits / 8) as usize;
    let block_align = channels as usize * bytes_per;
    let mut data = Vec::with_capacity(samples.len() * bytes_per);
    for &raw in samples {
        let s = raw.clamp(-1.0, 1.0);
        match bits {
            8 => data.push((s * 127.0 + 128.0).round().clamp(0.0, 255.0) as u8),
            16 => data.extend_from_slice(&((s * 32767.0).round() as i16).to_le_bytes()),
            24 => {
                let v = (s * 8_388_607.0).round() as i32;
                data.extend_from_slice(&[v as u8, (v >> 8) as u8, (v >> 16) as u8]);
            }
            _ => panic!("unsupported bits {bits}"),
        }
    }
    let mut fmt = Vec::with_capacity(16);
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&channels.to_le_bytes());
    fmt.extend_from_slice(&sample_rate.to_le_bytes());
    fmt.extend_from_slice(&(sample_rate * block_align as u32).to_le_bytes());
    fmt.extend_from_slice(&(block_align as u16).to_le_bytes());
    fmt.extend_from_slice(&bits.to_le_bytes());
    let mut body = Vec::new();
    push_chunk(&mut body, b"fmt ", &fmt);
    if let Some((start, end)) = loop_points {
        let mut smpl = vec![0u8; 60];
        smpl[28..32].copy_from_slice(&1u32.to_le_bytes());
        smpl[44..48].copy_from_slice(&start.to_le_bytes());
        smpl[48..52].copy_from_slice(&(end.saturating_sub(1)).to_le_bytes());
        push_chunk(&mut body, b"smpl", &smpl);
    }
    push_chunk(&mut body, b"data", &data);
    let mut riff = Vec::with_capacity(12 + body.len());
    riff.extend_from_slice(b"RIFF");
    riff.extend_from_slice(&((4 + body.len()) as u32).to_le_bytes());
    riff.extend_from_slice(b"WAVE");
    riff.extend_from_slice(&body);
    riff
}

fn sample_ref_for(
    id: &str,
    uri: &str,
    format: SampleFormat,
    bytes: &[u8],
    sample_rate: u32,
    channels: u8,
    frames: u64,
) -> SampleRef {
    SampleRef {
        id: id.into(),
        asset_uri: uri.into(),
        sha256: oxitone_core::digest::sha256_text(Sha256::digest(bytes)),
        format,
        sample_rate,
        channels,
        frames,
        edits: None,
        musical_length_beats: None,
        provenance: None,
    }
}

fn temp_wav_path(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("oxitone-samples-{tag}-{nanos}.wav"))
}

#[test]
fn low_spec_8bit_and_24bit_samples_upsample_cleanly_across_sinc_tiers() {
    let src_rate = 11_025u32;
    let target_rate = 48_000u32;
    let src_frames = 2205usize; // 0.2 s
    let pcm = sine_interleaved(src_frames, 2, src_rate, 440.0);

    for (bits, tol) in [(8u16, 0.04f32), (16, 0.01), (24, 0.005)] {
        let wav = build_wav(2, src_rate, bits, &pcm, Some((220, 1764)));
        let decoded = decode_bytes(&wav, SampleFormat::Wav).unwrap();
        assert_eq!(decoded.sample_rate, src_rate);
        assert_eq!(decoded.metadata.source_bit_depth, Some(bits as u8));

        let mut sr_ref = sample_ref_for(
            "smp_low",
            "assets/low.wav",
            SampleFormat::Wav,
            &wav,
            src_rate,
            2,
            src_frames as u64,
        );
        sr_ref.musical_length_beats = Some(Beat::new(1, 1).unwrap());

        for quality in [
            ResampleQuality::Sinc64,
            ResampleQuality::Sinc256,
            ResampleQuality::Sinc512,
        ] {
            let prepared = prepare_with_quality(&sr_ref, &decoded, target_rate, quality).unwrap();
            assert_eq!(prepared.sample_rate, target_rate);
            let expected_frames = (src_frames as u64 * u64::from(target_rate)
                + u64::from(src_rate) / 2)
                / u64::from(src_rate);
            assert_eq!(prepared.frames(), expected_frames);
            assert_eq!(prepared.channels.len(), 2);

            let lp = prepared.loop_points.expect("remapped loop points");
            assert_eq!(
                lp.start_frame,
                (220u64 * u64::from(target_rate) + u64::from(src_rate) / 2) / u64::from(src_rate)
            );
            assert_eq!(
                lp.end_frame,
                (1764u64 * u64::from(target_rate) + u64::from(src_rate) / 2) / u64::from(src_rate)
            );

            let peak = prepared.channels[0]
                .iter()
                .fold(0.0f32, |m, &s| m.max(s.abs()));
            assert!(
                (peak - 0.5).abs() <= tol,
                "{bits}-bit {quality:?} unexpected peak {peak}"
            );
        }
    }
}

#[test]
fn extreme_low_8khz_sample_upsamples_to_96khz_without_nan_or_clipping() {
    let src_rate = 8_000u32;
    let src_frames = 1_600usize;
    let pcm = sine_interleaved(src_frames, 1, src_rate, 300.0);
    let wav = build_wav(1, src_rate, 16, &pcm, None);
    let decoded = decode_bytes(&wav, SampleFormat::Wav).unwrap();
    let sr_ref = sample_ref_for(
        "smp_8k",
        "assets/8k.wav",
        SampleFormat::Wav,
        &wav,
        src_rate,
        1,
        src_frames as u64,
    );

    let prepared =
        prepare_with_quality(&sr_ref, &decoded, 96_000, ResampleQuality::Sinc512).unwrap();
    assert_eq!(prepared.sample_rate, 96_000);
    assert_eq!(prepared.frames(), 19_200);
    assert!(prepared.channels[0]
        .iter()
        .all(|s| s.is_finite() && s.abs() <= 0.6));
}

#[test]
fn inspect_sample_reports_container_metadata_and_validates_paths() {
    let path = temp_wav_path("inspect");
    let pcm = sine_interleaved(512, 2, 22_050, 440.0);
    let wav = build_wav(2, 22_050, 24, &pcm, None);
    std::fs::write(&path, &wav).unwrap();

    let info = inspect_sample(&InspectSampleRequest {
        protocol_version: PROTOCOL_VERSION.into(),
        path: path.display().to_string(),
    })
    .unwrap();
    assert_eq!(info.format, SampleFormat::Wav);
    assert_eq!(info.sample_rate, 22_050);
    assert_eq!(info.channels, 2);
    assert_eq!(info.frames, 512);
    assert_eq!(info.source_bit_depth, Some(24));

    let err = inspect_sample(&InspectSampleRequest {
        protocol_version: PROTOCOL_VERSION.into(),
        path: String::new(),
    })
    .unwrap_err();
    assert_eq!(err.code, oxitone_core::error::codes::INVALID_PROJECT);

    let _ = std::fs::remove_file(path);
}
