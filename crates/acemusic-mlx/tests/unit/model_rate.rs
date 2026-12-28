//! Pure sine/impulse tests on the actual Metal kernels. No model or device I/O.
use super::*;

fn tone(rate: u32, hz: f64) -> Vec<f32> {
    (0..rate / 4)
        .map(|i| (std::f64::consts::TAU * hz * f64::from(i) / f64::from(rate)).sin() as f32)
        .collect()
}
fn snr(values: &[f32], reference: &[f32], stop: bool) -> f64 {
    assert_eq!(values.len(), reference.len());
    let mut err = 0.;
    for i in 512..values.len() - 512 {
        let ideal = if stop { 0. } else { f64::from(reference[i]) };
        err += (f64::from(values[i]) - ideal).powi(2);
    }
    10. * (0.5 * (values.len() - 1024) as f64 / err.max(1e-28)).log10()
}

#[test]
fn separator_uses_exact_ratios_in_both_directions() {
    let ctx = MetalContext::new().unwrap();
    for rate in [192_000u32, 32_000, 48_000, 96_000, 88_200, 47_996, 44_100] {
        let input = tone(rate, 997.);
        let n = input.len();
        let mut data = input.clone();
        data.resize(2 * n, 0.);
        let (converted, len, up, down) = to_model_rate(&ctx, &data, n, rate).unwrap();
        assert_eq!(len, 11_025);
        assert_eq!(up * 44_100, down * rate as usize);
        let db = snr(&converted[..len], &tone(44_100, 997.), false);
        let back = gpu_resample_rational(&ctx, &converted, 2, len, up, down, Some(n)).unwrap();
        let roundtrip = snr(&back[..n], &input, false);
        eprintln!("Metal {rate}→44100: {db:.2} dB, roundtrip: {roundtrip:.2} dB");
        assert!(db >= 100. && roundtrip >= 100.);
        assert!(back[n..].iter().all(|&v| v == 0.));
    }
}

#[test]
fn metal_resampling_preserves_highs_and_rejects_aliases() {
    let ctx = MetalContext::new().unwrap();
    for rate in [48_000, 96_000, 192_000] {
        let mut audio = tone(rate, 20_000.);
        let n = audio.len();
        audio.extend(tone(rate, 23_000.));
        let (converted, len, _, _) = to_model_rate(&ctx, &audio, n, rate).unwrap();
        let reference = tone(44_100, 20_000.);
        let high = snr(&converted[..len], &reference, false);
        let low = snr(&converted[len..], &reference, true);
        eprintln!("Metal {rate}→44100: 20kHz {high:.2} dB, rejection 23kHz {low:.2} dB");
        assert!(high >= 100. && low >= 100.);
    }
}

#[test]
fn separator_retains_both_edges_of_the_downsampling_kernel() {
    let ctx = MetalContext::new().unwrap();
    let frames = 12_800;
    let mut data = vec![0.; 2 * frames];
    // In 192 kHz -> 44.1 kHz the pulses land 1/640 output frames before
    // frame 376 and after frame 212. The outer taps are 0.8 table cells
    // inside the support, one at each end of the 256-tap prototype.
    data[1637] = 1.;
    data[frames + 923] = 1.;
    let (pcm, len, up, down) = to_model_rate(&ctx, &data, frames, 192_000).unwrap();
    assert_eq!((len, up, down), (2940, 640, 147));
    let last = pcm[376 - 128];
    let first = pcm[len + 212 + 128];
    assert!((first - 4.813_672e-8).abs() < 1e-13, "{first}");
    assert_eq!(first, last);
}
