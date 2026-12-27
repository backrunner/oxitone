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
fn short_nonempty_inputs_survive_downsampling() {
    assert_eq!(resample_channel(&[1.0], 192_000, 44_100).len(), 1);
    assert!(resample_channel(&[], 192_000, 44_100).is_empty());
    assert!(resample_channel(&[1.0], 0, 48_000).is_empty());
}

fn conversion_error_db(
    from: u32,
    to: u32,
    frequency: f64,
    quality: ResampleQuality,
    stop_band: bool,
) -> f64 {
    let input = sine(from as usize / 4, from, frequency);
    let out = resample_channel_with_quality(&input, from, to, quality);
    assert_eq!(out.len(), to as usize / 4);
    // Leave a complete stretched filter on either side of the tone.
    let skip = 320 * to.div_ceil(from) as usize;
    let mut signal = 0.0;
    let mut error = 0.0;
    for (k, &y) in out.iter().enumerate().skip(skip).take(out.len() - 2 * skip) {
        let ideal = (std::f64::consts::TAU * frequency * k as f64 / to as f64).sin();
        signal += if stop_band { 0.5 } else { ideal * ideal };
        let d = f64::from(y) - if stop_band { 0.0 } else { ideal };
        error += d * d;
    }
    10.0 * (signal / error).log10()
}

#[test]
fn passband_snr_and_alias_rejection_at_audio_rates() {
    for quality in [ResampleQuality::Sinc256, ResampleQuality::Sinc512] {
        for (from, to, hz, stop) in [
            (44_100, 48_000, 997., false),
            (44_100, 48_000, 20_000., false),
            (48_000, 44_100, 997., false),
            (48_000, 44_100, 20_000., false),
            (48_000, 96_000, 15_000., false),
            (96_000, 48_000, 20_000., false),
            (192_000, 48_000, 997., false),
            (192_000, 44_100, 20_000., false),
            (48_000, 8_000, 3_500., false),
            (8_000, 48_000, 3_500., false),
            (48_000, 44_100, 23_000., true),
            (96_000, 48_000, 25_500., true),
            (192_000, 44_100, 30_000., true),
            (48_000, 8_000, 5_000., true),
        ] {
            let db = conversion_error_db(from, to, hz, quality, stop);
            eprintln!("{quality:?} {from} -> {to}, {hz} Hz, stop={stop}: {db:.2} dB");
            assert!(
                db >= 100.,
                "{quality:?} {from} -> {to} at {hz} Hz: {db:.2} dB"
            );
        }
    }
}
