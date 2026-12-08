use super::*;

fn sine(frames: usize, rate: u32, freq: f64) -> Vec<f32> {
    (0..frames)
        .map(|i| (2.0 * std::f64::consts::PI * freq * i as f64 / rate as f64).sin() as f32)
        .collect()
}

#[test]
fn output_length_matches_rounded_ratio() {
    let input = sine(4410, 44100, 440.0);
    assert_eq!(resample_channel(&input, 44100, 48000).len(), 4800);
    assert_eq!(resample_channel(&input, 48000, 44100).len(), 4052);
    assert_eq!(resample_channel(&input, 44100, 44100).len(), 4410);
}

#[test]
fn upsample_snr_is_high() {
    let frames = 48000;
    let input = sine(frames, 48000, 997.0);
    let out = resample_channel(&input, 48000, 44100);
    let skip = 200;
    let mut signal = 0.0f64;
    let mut error = 0.0f64;
    for (k, &y) in out.iter().enumerate().skip(skip).take(out.len() - 2 * skip) {
        let ideal = (2.0 * std::f64::consts::PI * 997.0 * k as f64 / 44100.0).sin();
        signal += ideal * ideal;
        let d = y as f64 - ideal;
        error += d * d;
    }
    let snr_db = 10.0 * (signal / error).log10();
    assert!(snr_db > 60.0, "SNR {snr_db:.1} dB below 60 dB floor");
}

#[test]
fn downsample_snr_is_high() {
    let frames = 48000;
    let input = sine(frames, 48000, 2000.0);
    let out = resample_channel(&input, 48000, 24000);
    let skip = 500;
    let mut signal = 0.0f64;
    let mut error = 0.0f64;
    for (k, &y) in out.iter().enumerate().skip(skip).take(out.len() - 2 * skip) {
        let ideal = (2.0 * std::f64::consts::PI * 2000.0 * k as f64 / 24000.0).sin();
        signal += ideal * ideal;
        let d = y as f64 - ideal;
        error += d * d;
    }
    let snr_db = 10.0 * (signal / error).log10();
    assert!(snr_db > 60.0, "SNR {snr_db:.1} dB below 60 dB floor");
}
