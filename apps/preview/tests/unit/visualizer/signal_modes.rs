use crate::visualizer::{
    fft::map_log_spectrum,
    fft::FftScratch,
    oscilloscope::{active, channels, levels, OscilloscopeState},
    spectrum::{envelope, SpectrumState},
    Params,
};
use std::collections::BTreeMap;

#[test]
fn projection_and_active_timebase_follow_the_selected_mode() {
    for mode in 0..=2 {
        assert_eq!(active(mode, "windowBeats"), mode == 2);
        assert_eq!(active(mode, "windowMs"), mode != 2);
        assert_eq!(active(mode, "triggerLevel"), mode == 0);
        assert!(active(mode, "gainDb"));
    }
    assert_eq!(channels([0.75, -0.25], 0), [0.75, -0.25]);
    assert_eq!(channels([0.75, -0.25], 1), [0.75, -0.25]);
    assert_eq!(channels([0.75, -0.25], 2), [0.25, 0.5]);

    let mut state = OscilloscopeState::default();
    state.push(&[0.8; 240], 48_000.);
    assert_eq!(state.window_slice(1, 3000, 0., 0).len(), 120);
    state.push(&[0.; 96], 96_000.);
    assert_eq!(state.window_slice(2, 3000, 0., 0).len(), 48);
    assert!(!state.has_signal());
}

#[test]
fn changing_the_spectrum_basis_does_not_relabel_or_hold_the_last_trace() {
    let mut s = SpectrumState::default();
    let mut f = FftScratch::default();
    let mut map = BTreeMap::from([("channelMode".into(), 1.)]);
    let samples: Vec<_> = (0..4096)
        .flat_map(|i| {
            let x = ((i % 32) as f32 * std::f32::consts::TAU / 32.).sin();
            [x, -x]
        })
        .collect();
    s.push(&samples, 48_000., &mut f, &Params::Map(Some(&map)));
    assert_eq!(s.displayed_mode(), Some(1));
    assert!(s.peak().is_some());
    assert!(s.peak_hold_db().iter().any(|db| *db > -0.5));
    map.insert("channelMode".into(), 2.);
    s.push(&samples, 48_000., &mut f, &Params::Map(Some(&map)));
    assert_eq!(s.displayed_mode(), Some(2));
    assert!(s.peak().is_none());
    assert!(s.primary_db().iter().all(|db| *db < -170.));
    assert!(s.peak_hold_db().iter().all(|db| *db < -170.));
    assert!(s.secondary_db().iter().any(|db| *db > -0.5));
}

#[test]
fn a_band_with_one_fft_center_does_not_attenuate_that_bin() {
    let mut raw = vec![-180.; 1024];
    raw[64] = -0.1;
    let mut mapped = vec![];
    for n in [128, 448, 512] {
        map_log_spectrum(&raw, 48_000., 2048, 0., n, &mut mapped);
        let peak = mapped.iter().copied().fold(-180_f32, f32::max);
        assert_eq!(peak, raw[64]);
    }
}

#[test]
fn stereo_spectrum_preserves_side_power_and_is_independent_of_poll_partition() {
    let mut fft = FftScratch::default();
    let p = Params::Map(None);
    let mut samples: Vec<_> = (0..4096)
        .flat_map(|i| {
            let x = (std::f64::consts::TAU * i as f64 / 32.).sin() as f32 * 0.5;
            [x, -x]
        })
        .collect();
    let mut a = SpectrumState::default();
    a.push(&samples, 48000., &mut fft, &p);
    let (hz, db) = a.peak().unwrap();
    assert!((hz - 1500.).abs() < 0.01 && (db + 6.0206).abs() < 0.001);
    let max = |bands: &[f32]| bands.iter().copied().fold(-180., f32::max);
    let held = max(a.peak_hold_db());
    let silence = [0.; 2 * 4096];
    a.push(&silence, 48000., &mut fft, &p);
    assert!((max(a.peak_hold_db()) - (held - 7.5 * 4096. / 48000.)).abs() < 0.001);
    samples.extend_from_slice(&silence);
    let mut b = SpectrumState::default();
    for chunk in samples.chunks(2 * 317) {
        b.push(chunk, 48000., &mut fft, &p);
    }
    assert_eq!(a.primary_db(), b.primary_db());
    assert_eq!(a.peak_hold_db(), b.peak_hold_db());
    assert!(b.peak().is_none());
    assert!(!b.push(&[0.; 64], 48000., &mut fft, &p));
}

#[test]
fn scope_keeps_a_slow_trigger_in_short_windows_and_measures_only_visible_frames() {
    let mut s = OscilloscopeState::default();
    let mut data = vec![-0.1; 2 * 500];
    data.extend([0.5; 2 * 300]);
    data.extend([0.25; 2 * 500]);
    s.push(&data, 48_000.);
    assert_eq!(levels(&s.window_slice(0, 97, 0., 0)), (0.5, 0.5, 0.5));
    assert_eq!(levels(&s.window_slice(1, 97, 0., 0)), (0.25, 0.25, 0.25));
    assert_eq!(channels([f32::MAX, -f32::MAX], 2), [0., f32::MAX]);
    assert_eq!(levels(&[[f32::MAX; 2]]), (f32::MAX, f32::MAX, f32::MAX));
}

#[test]
fn display_smoothing_keeps_peak_levels_and_can_be_disabled() {
    let mut bins = [-180.; 512];
    bins[0] = -15.;
    bins[123] = -3.;
    bins[125] = -5.;
    bins[511] = -7.;
    assert!(envelope(&bins, 48000., 0.).eq(bins));
    assert!(envelope(&[], 48000., 1.).next().is_none());
    let curve: Vec<_> = envelope(&bins, 48000., 0.65).collect();
    assert_eq!((curve[0], curve[123], curve[511]), (-15., -3., -7.));
    assert!((-7. ..-5.).contains(&curve[124]));
    assert_eq!(curve[140], -180.);
    assert!(curve
        .iter()
        .zip(bins)
        .all(|(&db, raw)| db >= raw && db <= -3.));
}

#[test]
fn interpolating_sparse_fft_bins_preserves_bounds_and_the_raw_extrema() {
    let mut bands = vec![];
    let mut source = [-85.; 512];
    source[2] = -6.;
    source[3] = -84.;
    source[4] = -19.;
    map_log_spectrum(&source, 48000., 1024, 0., 512, &mut bands);
    assert!(bands.iter().all(|x| (-85. ..=-6.).contains(x)));
    assert!(bands.contains(&-6.));
    assert!(bands.contains(&-84.));
    assert!(bands.contains(&-19.));
}
