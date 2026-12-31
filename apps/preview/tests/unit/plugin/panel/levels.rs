use super::{decibels, Levels, FLOOR_DB};

#[test]
fn levels_rise_at_once_and_release_to_silence() {
    let mut levels = Levels::default();
    let loud = vec![[0.5, -0.25]; 512];
    assert!(levels.step(Some(&loud), 1.));
    assert_eq!(levels.peak, [0.5, 0.25]);
    assert!(levels
        .wave
        .unwrap()
        .iter()
        .all(|b| (b.low, b.mean, b.high) == (0.125, 0.125, 0.125)));
    levels.step(None, 1.);
    assert!(levels.peak[0] < 0.5 && levels.hold[0] > levels.peak[0]);
    assert!(levels.wave.is_none());
    for _ in 0..400 {
        levels.step(None, 1.);
    }
    assert_eq!((levels.peak, levels.hold), ([0.; 2], [0.; 2]));
    assert_eq!(levels.needle, FLOOR_DB);
    // A settled meter must not keep the window repainting.
    assert!(!levels.step(None, 1.));
}

#[test]
fn miniature_preserves_off_stride_extrema_without_aliasing_them_into_a_tone() {
    let mut wave = [[0.; 2]; 1024];
    wave[5] = [0.9; 2];
    wave[6] = [-0.9; 2];
    let bins = super::miniature(&wave);
    assert_eq!((bins[0].low, bins[0].high), (-0.9, 0.9));
    assert!(bins.iter().all(|b| b.mean == 0.));
    assert!(super::miniature(&[[0.25; 2]; 3])
        .iter()
        .all(|b| b.mean == 0.25));
}

#[test]
fn needle_follows_average_level_with_inertia() {
    let mut levels = Levels::default();
    let tone = vec![[0.5, 0.5]; 512];
    levels.step(Some(&tone), 1.);
    assert!(levels.needle < decibels(0.5));
    for _ in 0..100 {
        levels.step(Some(&tone), 1.);
    }
    assert!((levels.needle - decibels(0.5)).abs() < 0.1);
}

#[test]
fn sustained_overload_keeps_the_needle_bounded_and_releases_on_pause() {
    let mut levels = Levels::default();
    for _ in 0..500 {
        levels.step(Some(&[[4., -4.]; 64]), 1.);
    }
    assert_eq!(levels.peak, [4., 4.]);
    assert_eq!(levels.needle, 6.);
    for _ in 0..64 {
        levels.step(None, 1.);
    }
    assert_eq!(levels.needle, FLOOR_DB);
}

#[test]
fn notifying_during_drag_cannot_speed_up_a_meter() {
    use std::time::{Duration, Instant};
    let t = Instant::now();
    let mut a = Levels::default();
    let mut b = Levels::default();
    for m in [&mut a, &mut b] {
        assert!(m.observe(Some(&[[0.7, -0.25]; 16]), t));
    }
    for _ in 0..100 {
        assert!(!a.observe(None, t));
    }
    a.observe(None, t + Duration::from_millis(66));
    b.observe(None, t + Duration::from_millis(33));
    b.observe(None, t + Duration::from_millis(66));
    assert!((a.hold[0] - b.hold[0]).abs() < 1e-6);
    assert!((a.peak[0] - b.peak[0]).abs() < 1e-6);
    assert!((a.needle - b.needle).abs() < 1e-4);
}
