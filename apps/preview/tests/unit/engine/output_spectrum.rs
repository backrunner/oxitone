use super::*;

const RATE: f64 = 48_000.;

fn side_tone() -> Vec<f32> {
    (0..WINDOW)
        .flat_map(|i| {
            let a = (std::f32::consts::TAU * (i as f32 / WINDOW as f32) * 85.).sin() * 0.5;
            [a, -a]
        })
        .collect()
}

#[test]
fn log_scale_and_stereo_peak_match_a_side_only_tone_and_release_in_sample_time() {
    let mut monitor = OutputSpectrum::default();
    let tone = side_tone();
    for block in tone.chunks(WINDOW / 2) {
        assert!(monitor.request(RATE).is_none());
        monitor.update(block, true, false);
    }
    let first = monitor.request(RATE).unwrap();
    assert!(Arc::ptr_eq(&first, &monitor.request(RATE).unwrap()));
    let &(x, y) = first.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    let hz = 20. * 1000_f32.powf(x);
    assert!((hz - 996.09).abs() < 11.);
    assert!((y * FLOOR + 6.02).abs() < 2.);
    monitor.update(&[0.; WINDOW * 2], true, false);
    let decay = monitor.request(RATE).unwrap();
    let y2 = decay.iter().map(|p| p.1).fold(1., f32::min);
    assert!(((y2 - y) * -FLOOR - 4.096).abs() < 0.01);
}

#[test]
fn no_poll_demand_no_fft_and_no_old_trace_after_discontinuity_stop_or_rate_change() {
    let mut monitor = OutputSpectrum::default();
    let tone = side_tone();
    monitor.update(&tone, true, false);
    assert!(monitor.active.is_none());
    assert!(monitor.request(RATE).is_none());
    monitor.update(&tone, true, false);
    assert!(monitor.request(RATE).is_some());
    monitor.update(&tone[..40], true, true);
    assert!(monitor.request(RATE).is_none());
    monitor.update(&tone, true, false);
    assert!(monitor.request(44_100.).is_none());
    monitor.update(&tone[..40], true, false);
    assert!(monitor.request(44_100.).is_none());
    monitor.update(&tone, true, false);
    assert!(monitor.request(44_100.).is_some());
    monitor.update(&[], false, false);
    assert!(monitor.request(44_100.).is_none());
    monitor.update(&tone, true, false);
    monitor.update(&tone, true, false);
    assert!(monitor.active.is_none());
}

#[test]
fn overlay_softens_narrow_dips_without_moving_or_raising_the_peak() {
    let mut a = Analyzer::new(RATE);
    a.append(&side_tone());
    let curve = a.curve.as_ref().unwrap();
    let strongest = a.bands.iter().copied().fold(FLOOR, f32::max);
    let actual = curve.iter().map(|p| p.1 * FLOOR).fold(FLOOR, f32::max);
    assert!((actual - strongest).abs() < 1e-4);
    let center = a.bands.iter().position(|&x| x == strongest).unwrap();
    assert!((curve[center].1 * FLOOR - strongest).abs() < 1e-4);
    assert!(curve
        .iter()
        .zip(&a.bands)
        .any(|(p, db)| p.1 * FLOOR > db + 1.));
}

#[test]
fn an_irregular_poll_cannot_skip_a_transient_or_change_the_release() {
    let mut signal = vec![0.; WINDOW * 6];
    signal[WINDOW * 2 + 50] = 1.;
    let mut a = Analyzer::new(RATE);
    let mut b = Analyzer::new(RATE);
    a.append(&signal);
    for block in signal.chunks(2 * 703) {
        b.append(block);
    }
    assert!(a.bands.iter().any(|&v| v > FLOOR));
    assert_eq!(a.bands, b.bands);
}
