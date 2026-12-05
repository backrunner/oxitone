//! Regression tests for joint-stereo WSOLA time-stretching and multi-tap Sinc resampling.

use std::f64::consts::TAU;

use oxitone_core::wire::ResampleQuality;
use oxitone_dsp::resample::SincResampler;
use oxitone_dsp::wsola::{window_for_sample_rate, StereoWsola, MAX_RATIO, MIN_RATIO};

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    (sum / samples.len() as f64).sqrt() as f32
}

fn goertzel_mag(samples: &[f32], freq_hz: f64, sample_rate: f64) -> f64 {
    let omega = TAU * freq_hz / sample_rate;
    let coeff = 2.0 * omega.cos();
    let (mut q1, mut q2) = (0.0f64, 0.0f64);
    for &s in samples {
        let q0 = coeff * q1 - q2 + f64::from(s);
        q2 = q1;
        q1 = q0;
    }
    (q1 * q1 + q2 * q2 - q1 * q2 * coeff).max(0.0).sqrt() * 2.0 / samples.len() as f64
}

fn run_stereo_wsola(in_l: &[f32], in_r: &[f32], ratio: f64, sr: u32) -> (Vec<f32>, Vec<f32>) {
    let win = window_for_sample_rate(f64::from(sr));
    let hop_s = win / 4;
    let mut wsola = StereoWsola::new(win, hop_s.max(256));
    let mut offset = 0usize;
    let mut out_l = Vec::new();
    let mut out_r = Vec::new();
    let mut scratch_l = vec![0.0f32; hop_s * 2];
    let mut scratch_r = vec![0.0f32; hop_s * 2];
    let target_len = ((in_l.len() as f64) * ratio).floor() as usize;

    while out_l.len() < target_len {
        while !wsola.can_place_grain() && offset < in_l.len() {
            let need = (wsola.required_input_frames() - wsola.total_fed()) as usize;
            let take = need.min(in_l.len() - offset).max(1);
            wsola.push_input(&in_l[offset..offset + take], &in_r[offset..offset + take]);
            offset += take;
        }
        if !wsola.can_place_grain() {
            break;
        }
        let Ok(n) = wsola.synthesize_grain(ratio, &mut scratch_l, &mut scratch_r) else {
            break;
        };
        if n == 0 {
            break;
        }
        out_l.extend_from_slice(&scratch_l[..n]);
        out_r.extend_from_slice(&scratch_r[..n]);
    }
    (out_l, out_r)
}

#[test]
fn stereo_wsola_preserves_interchannel_balance_and_avoids_ratio_four_notches() {
    let sr = 48_000u32;
    let len = sr as usize; // 1.0 s
    let in_l: Vec<f32> = (0..len)
        .map(|i| (TAU * 220.0 * i as f64 / sr as f64).sin() as f32 * 0.6)
        .collect();
    let in_r: Vec<f32> = in_l.iter().map(|&x| x * 0.7).collect();

    // Grain-0 unity prefix must start cleanly without zero splice at beat 0.
    let (u_l, u_r) = run_stereo_wsola(&in_l, &in_r, 1.0, sr);
    assert!(u_l.len() > 2048);
    let win = window_for_sample_rate(f64::from(sr));
    let hop = win / 4;
    for i in 0..hop {
        assert!(
            (u_l[i] - in_l[i]).abs() < 1e-5,
            "grain 0 left mismatch at {i}"
        );
        assert!(
            (u_r[i] - in_r[i]).abs() < 1e-5,
            "grain 0 right mismatch at {i}"
        );
    }

    // Ratio 4.0 (MAX_RATIO) must stay continuous and phase-locked across L/R without dead notches.
    assert!((MAX_RATIO - 4.0).abs() < 1e-12);
    assert!((MIN_RATIO - 0.25).abs() < 1e-12);
    let (s_l, s_r) = run_stereo_wsola(&in_l, &in_r, MAX_RATIO, sr);
    assert!(s_l.len() >= len * 3);
    for (idx, chunk) in s_l[hop..len * 3].chunks_exact(512).enumerate() {
        let energy = rms(chunk);
        assert!(energy > 0.25, "notch detected at block {idx}: rms={energy}");
    }
    for (&l, &r) in s_l.iter().zip(s_r.iter()).skip(hop).take(48_000) {
        assert!(
            (r - l * 0.7).abs() < 1e-4,
            "joint stereo balance drifted: l={l}, r={r}"
        );
    }
}

#[test]
fn sinc_qualities_upsample_low_rate_audio_with_increasing_stopband_rejection() {
    let in_rate = 11_025.0;
    let out_rate = 48_000.0;
    let step = in_rate / out_rate;
    let src_len = 4096usize;
    let src: Vec<f32> = (0..src_len)
        .map(|i| (TAU * 1_000.0 * i as f64 / in_rate).sin() as f32 * 0.5)
        .collect();

    let mut stopband_db = Vec::new();
    for (quality, expected_taps) in [
        (ResampleQuality::Sinc64, 64usize),
        (ResampleQuality::Sinc256, 256),
        (ResampleQuality::Sinc512, 512),
    ] {
        let mut r = SincResampler::with_quality(quality, step.max(1.0), 4096);
        assert_eq!(r.base_taps(), expected_taps);
        let head = r.latency_input_frames(step).round() as usize;
        let mut feed = vec![0.0f32; head];
        feed.extend_from_slice(&src);
        feed.resize(feed.len() + head + 512, 0.0);

        let expected_out = (src_len as f64 / step).round() as usize;
        let mut out = vec![0.0f32; expected_out];
        let p = r.process(&feed, &mut out, step);
        assert_eq!(p.produced, expected_out);

        let body = &out[2048..expected_out - 2048];
        let pass = goertzel_mag(body, 1_000.0, out_rate);
        assert!(
            (pass - 0.5).abs() < 0.02,
            "{quality:?} passband gain={pass}"
        );

        // Worst image/alias component above 11.025 kHz - 1 kHz = 10.025 kHz must be negligible.
        let image = goertzel_mag(body, 10_025.0, out_rate);
        let db = 20.0 * (image / pass).max(1e-12).log10();
        assert!(
            db < -70.0,
            "{quality:?} stopband image too loud: {db:.1} dB"
        );
        stopband_db.push(db);
    }

    assert!(stopband_db[2] <= stopband_db[0] + 1.0);
}
