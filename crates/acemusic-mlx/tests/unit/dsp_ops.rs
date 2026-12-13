use super::*;

fn snr_db(reference: &[f32], estimate: &[f32]) -> f64 {
    assert_eq!(reference.len(), estimate.len());
    let mut sig = 1e-18_f64;
    let mut err = 1e-18_f64;
    for (&r, &e) in reference.iter().zip(estimate.iter()) {
        let rf = r as f64;
        let df = rf - (e as f64);
        sig += rf * rf;
        err += df * df;
    }
    10.0 * (sig / err).log10()
}

#[test]
fn gpu_stft_istft_and_polyphase_resampler_roundtrip() {
    let ctx = MetalContext::new().expect("MetalContext");
    let sr_48 = 48_000usize;
    let mut sig = vec![0.0_f32; 2 * sr_48];
    for i in 0..sr_48 {
        let t = (i as f32) / (sr_48 as f32);
        let tau = 2.0 * std::f32::consts::PI * t;
        sig[i] = 0.4 * (440.0 * tau).sin() + 0.2 * (1760.0 * tau).sin();
        sig[sr_48 + i] = 0.35 * (330.0 * tau).cos() + 0.15 * (3520.0 * tau).sin();
    }

    let (spec, frames) = gpu_stft_2048(&ctx, &sig, 2, sr_48, 512).expect("STFT");
    let recon = gpu_istft_2048(&ctx, &spec, 2, frames, sr_48, 512, false).expect("iSTFT");

    let ch0_snr = snr_db(&sig[2048..sr_48 - 2048], &recon[2048..sr_48 - 2048]);
    let ch1_snr = snr_db(
        &sig[sr_48 + 2048..2 * sr_48 - 2048],
        &recon[sr_48 + 2048..2 * sr_48 - 2048],
    );
    assert!(
        ch0_snr > 100.0,
        "STFT->iSTFT ch0 SNR too low: {ch0_snr:.2} dB"
    );
    assert!(
        ch1_snr > 100.0,
        "STFT->iSTFT ch1 SNR too low: {ch1_snr:.2} dB"
    );

    let x44 =
        gpu_resample_rational(&ctx, &sig, 2, sr_48, 147, 160, Some(44_100)).expect("48k->44.1k");
    let back48 =
        gpu_resample_rational(&ctx, &x44, 2, 44_100, 160, 147, Some(sr_48)).expect("44.1k->48k");
    let rs_snr = snr_db(&sig[2000..sr_48 - 2000], &back48[2000..sr_48 - 2000]);
    assert!(
        rs_snr > 55.0,
        "48k->44.1k->48k roundtrip SNR too low: {rs_snr:.2} dB"
    );
}

#[test]
fn complex_wiener_conservation_matches_target_bus() {
    let ctx = MetalContext::new().expect("MetalContext");
    let bins = 2 * 129 * 16;
    let k_stems = 5usize;
    let bus: Vec<f32> = (0..bins * 2)
        .map(|i| (((i * 37 + 11) % 997) as f32 / 498.5) - 1.0)
        .collect();
    let ests: Vec<f32> = (0..k_stems * bins * 2)
        .map(|i| (((i * 53 + 7) % 1009) as f32 / 504.5) - 1.0)
        .collect();

    let (app, mut recon) = complex_wiener_apportion(&ctx, &bus, &ests, k_stems).expect("wiener");
    for k in 0..k_stems {
        let base = k * bins * 2;
        for i in 0..bins * 2 {
            recon[i] += app[base + i];
        }
    }
    let snr = snr_db(&bus, &recon);
    assert!(snr > 110.0, "Wiener conservation SNR too low: {snr:.2} dB");
}
