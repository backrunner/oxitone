use super::*;

#[test]
fn bus_meter_tracks_peak_and_rms() {
    let mut meter = BusMeter::new();
    meter.add_block(&[0.5, -0.5], &[0.25, -0.25]);
    assert_eq!(meter.peak(), 0.5);
    let expect = (((0.25f64 + 0.0625) / 2.0).sqrt()) as f32;
    assert!((meter.rms() - expect).abs() < 1e-6);
    meter.reset();
    assert_eq!(meter.peak(), 0.0);
}

#[test]
fn true_peak_exceeds_sample_peak_on_intersample_maxima() {
    let mut meter = TruePeakMeter::new(256);
    // fs/4 sine sampled at ±√2/2: the reconstructed inter-sample peak
    // reaches ~1.0, above the 0.707 sample peak.
    let buf: Vec<f32> = (0..256)
        .map(|i| {
            (core::f64::consts::FRAC_PI_2 * i as f64 + core::f64::consts::FRAC_PI_4).sin() as f32
        })
        .collect();
    meter.add_block(&buf, &buf);
    assert!(meter.true_peak() > 0.9, "true peak {}", meter.true_peak());
    meter.reset();
    assert_eq!(meter.true_peak(), 0.0);
}

#[test]
fn mixed_polarity_channels_keep_independent_peaks_through_flush() {
    let mut meter = TruePeakMeter::new(1);
    let loud = 0.9 * f32::MAX;
    meter.add_block(&[0., 0.], &[loud, loud]);
    let peak = meter.flushed_true_peak();
    assert!(peak.is_finite() && peak > f64::from(f32::MAX));
    meter.reset();
    meter.add_block(&[-loud, -loud], &[0.25, 0.25]);
    assert_eq!(meter.flushed_true_peak(), peak);
    meter.flush();
    assert_eq!(meter.true_peak(), peak);
    meter.reset();
    assert_eq!(meter.flushed_true_peak(), 0.);
}
