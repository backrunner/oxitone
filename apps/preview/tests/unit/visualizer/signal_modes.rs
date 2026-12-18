use crate::visualizer::{
    fft::map_log_spectrum,
    fft::FftScratch,
    oscilloscope::{active, channels, OscilloscopeState},
    spectrum::SpectrumState,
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
    assert_eq!(state.peak(), 0.);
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
