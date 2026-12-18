use super::*;

#[test]
fn tape_travel_follows_frames_at_the_selected_speed_across_different_rates() {
    for rate in [44_100, 48_000, 96_000, 192_000] {
        let mut reels = Reels::default();
        assert!(!reels.step(1, 0, rate, 15.));
        let tick = u64::from(rate) / 20;
        assert!(reels.step(1, tick, rate, 15.));
        let travel = TAU - reels.phase;
        assert!((travel * RADIUS_INCHES - 0.75).abs() < 1e-9);
        assert!(reels.step(1, 2 * tick, rate, 30.));
        assert!((TAU - reels.phase - 3. * travel).abs() < 1e-9);
        for frame in 3..500 {
            assert!(reels.step(1, frame * tick, rate, 30.));
            assert!((0.0..TAU).contains(&reels.phase));
        }
    }
}

#[test]
fn waiting_pausing_or_locating_does_not_spin_or_reset_the_spools() {
    let mut reels = Reels::default();
    assert!(!reels.step(1, 48_000, 48_000, 30.));
    assert!(reels.step(1, 48_800, 48_000, 30.));
    let angle = reels.angle();
    assert!(!reels.step(1, 48_800, 48_000, 30.));
    assert!(!reels.step(1, 2_000, 48_000, 30.));
    assert!(!reels.step(2, 2_100, 48_000, 30.));
    assert!(!reels.step(2, 480_000, 48_000, 30.));
    assert!(!reels.hold());
    assert!(!reels.step(2, 480_100, 48_000, 30.));
    assert_eq!(reels.angle(), angle);
    assert!(reels.step(2, 480_200, 48_000, 30.));
}
