use super::*;
use std::collections::BTreeMap;

fn tone(n: usize, r: f32) -> Vec<f32> {
    (0..n)
        .flat_map(|i| {
            let x = 0.5 * (std::f32::consts::TAU * (i % 32) as f32 / 32.).sin();
            [x, r * x]
        })
        .collect()
}

fn peak(mode: i32, r: f32) -> f32 {
    let mut s = SpectrogramState::default();
    let p = BTreeMap::from([("channelMode".into(), f64::from(mode))]);
    s.push(
        &tone(1920, r),
        48_000.,
        &mut FftScratch::default(),
        &Params::Map(Some(&p)),
    );
    s.columns[0].iter().copied().fold(-180., f32::max)
}

#[test]
fn power_does_not_cancel_when_channels_are_inverted() {
    let stereo = peak(0, 1.);
    assert!((stereo + 6.02).abs() < 0.1);
    assert!((peak(0, -1.) - stereo).abs() < 0.001);
    assert!((peak(0, 0.) - stereo + 3.01).abs() < 0.01);
    assert!(peak(1, -1.) < -160.);
    assert!(peak(2, 1.) < -160.);
    assert!((peak(2, -1.) - stereo).abs() < 0.001);
}

#[test]
fn slow_columns_include_transients_before_the_last_fft_window() {
    let map = BTreeMap::from([("speed".into(), 0.), ("resolution".into(), 0.)]);
    let mut s = SpectrogramState::default();
    let mut frames = vec![0.; 2 * 3840];
    frames[20] = 1.;
    s.push(
        &frames,
        48000.,
        &mut FftScratch::default(),
        &Params::Map(Some(&map)),
    );
    assert_eq!(s.columns.len(), 1);
    // The first hop ends at frame 256. The impulse at index 10 lands on
    // Hann coefficient 266. A one-sided impulse carries half stereo power.
    let weight = 0.5 - 0.5 * (std::f64::consts::TAU * 266. / 511.).cos();
    let expected = 20. * (4. * weight / 511. / 2_f64.sqrt()).log10();
    assert!(s.columns[0]
        .iter()
        .all(|&db| (f64::from(db) - expected).abs() < 0.001));
}

#[test]
fn coordinates_and_clock_follow_audio_frames_independent_of_ui_chunk_size() {
    let mut fft = FftScratch::default();
    let p = Params::Map(None);
    let signal = tone(6 * 1920 + 77, 1.);
    let mut a = SpectrogramState::default();
    let mut b = SpectrogramState::default();
    a.push(&signal, 48_000., &mut fft, &p);
    for part in signal.chunks(638) {
        b.push(part, 48_000., &mut fft, &p);
    }
    assert_eq!(a.columns.len(), 6);
    assert_eq!(a.columns, b.columns);
    assert_eq!(a.pending, 77);
    assert_eq!(a.settings().unwrap().span(), 6.4);
    assert_eq!(a.probe(0.5, 0.5), None);
    assert_eq!(
        a.probe(1., 0.),
        Some((COLUMNS - 1, BANDS - 1, a.columns[5][BANDS - 1]))
    );
    assert_eq!(a.probe(1., 1.), Some((COLUMNS - 1, 0, a.columns[5][0])));
    a.push(&tone(1764, 1.), 44_100., &mut fft, &p);
    assert_eq!(a.columns.len(), 1);
    assert_eq!(a.pending, 0);
    let quick = BTreeMap::from([("speed".to_owned(), 2.)]);
    a.push(
        &tone(1764, 1.),
        44_100.,
        &mut fft,
        &Params::Map(Some(&quick)),
    );
    assert_eq!(a.columns.len(), 2);
    assert_eq!(a.settings().unwrap().span(), 3.2);
}
