use super::{decibels, Levels, FLOOR_DB};

#[test]
fn levels_rise_at_once_and_release_to_silence() {
    let mut levels = Levels::default();
    let loud = vec![[0.5, -0.25]; 512];
    assert!(levels.step(Some(&loud)));
    assert_eq!(levels.peak, [0.5, 0.25]);
    assert_eq!(levels.wave.len(), 512);
    levels.step(None);
    assert!(levels.peak[0] < 0.5 && levels.hold[0] > levels.peak[0]);
    assert!(levels.wave.is_empty());
    for _ in 0..400 {
        levels.step(None);
    }
    assert_eq!((levels.peak, levels.hold), ([0.; 2], [0.; 2]));
    assert_eq!(levels.needle, FLOOR_DB);
    // A settled meter must not keep the window repainting.
    assert!(!levels.step(None));
}

#[test]
fn needle_follows_average_level_with_inertia() {
    let mut levels = Levels::default();
    let tone = vec![[0.5, 0.5]; 512];
    levels.step(Some(&tone));
    assert!(levels.needle < decibels(0.5));
    for _ in 0..100 {
        levels.step(Some(&tone));
    }
    assert!((levels.needle - decibels(0.5)).abs() < 0.1);
}

#[test]
fn sustained_overload_keeps_the_needle_bounded_and_releases_on_pause() {
    let mut levels = Levels::default();
    for _ in 0..500 {
        levels.step(Some(&[[4., -4.]; 64]));
    }
    assert_eq!(levels.peak, [4., 4.]);
    assert_eq!(levels.needle, 6.);
    for _ in 0..64 {
        levels.step(None);
    }
    assert_eq!(levels.needle, FLOOR_DB);
}
