use super::*;

#[test]
fn tape_travel_follows_frames_at_the_selected_speed_across_different_rates() {
    for rate in [44_100, 48_000, 96_000, 192_000] {
        let now = Instant::now();
        let mut reels = Reels::default();
        assert!(!reels.step(now, 1, 0, rate, 15.));
        let tick = u64::from(rate) / 20;
        assert!(reels.step(now, 1, tick, rate, 15.));
        let travel = TAU - reels.phase;
        assert!((travel * RADIUS_INCHES - 0.75).abs() < 1e-9);
        assert!(reels.step(now, 1, 2 * tick, rate, 30.));
        assert!((TAU - reels.phase - 3. * travel).abs() < 1e-9);
        for frame in 3..500 {
            assert!(reels.step(now, 1, frame * tick, rate, 30.));
            assert!((0.0..TAU).contains(&reels.phase));
        }
    }
}

#[test]
fn waiting_pausing_or_locating_does_not_spin_or_reset_the_spools() {
    let now = Instant::now();
    let mut reels = Reels::default();
    assert!(!reels.step(now, 1, 48_000, 48_000, 30.));
    assert!(reels.step(now, 1, 48_800, 48_000, 30.));
    let angle = reels.pose(now).0;
    assert!(!reels.step(now, 1, 48_800, 48_000, 30.));
    assert!(reels.step(now, 1, 2_000, 48_000, 30.));
    assert!(!reels.step(now, 2, 2_100, 48_000, 30.));
    assert!(!reels.step(now, 2, 480_000, 48_000, 30.));
    assert!(!reels.hold(now));
    assert!(!reels.step(now, 2, 480_100, 48_000, 30.));
    assert_eq!(reels.pose(now).0, angle);
    assert!(reels.step(now, 2, 480_200, 48_000, 30.));
}

#[test]
fn display_frames_interpolate_heard_motion_but_stop_at_the_last_report() {
    let t = Instant::now();
    let mut reels = Reels::default();
    let at = |ms| t + Duration::from_millis(ms);
    reels.step(t, 1, 0, 48000, 15.);
    reels.step(at(40), 1, 1920, 48000, 15.);
    let (a, moving) = reels.pose(at(50));
    let (b, _) = reels.pose(at(60));
    let (c, done) = reels.pose(at(100));
    assert!(moving && !done && a > b && b > c);
    assert_eq!(reels.pose(at(1010)), (c, false));
    reels.step(at(1010), 1, 2880, 48000, 30.);
    assert_eq!(reels.pose(at(1030)), (c, false));
    reels.step(at(1040), 1, 4320, 48000, 30.);
    let halfway = reels.pose(at(1055)).0;
    assert!(reels.hold(at(1055)));
    assert_eq!(reels.pose(at(5000)), (halfway, false));
}
