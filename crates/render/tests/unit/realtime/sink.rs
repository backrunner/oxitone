use super::*;

#[test]
fn on_time_pulls_preserve_nominal_deadlines() {
    let start = Instant::now();
    let period = Duration::from_millis(3);
    let now = start + Duration::from_millis(1);
    assert_eq!(
        next_pull(start, now, period),
        (start + period, Duration::from_millis(2))
    );
}

#[test]
fn late_pulls_wait_a_full_period_instead_of_bursting() {
    let start = Instant::now();
    let period = Duration::from_millis(3);
    for elapsed in [3, 4, 100] {
        let now = start + Duration::from_millis(elapsed);
        let (deadline, wait) = next_pull(start, now, period);
        assert_eq!(wait, period);
        assert_eq!(deadline, now + period);
        // The following on-time pull also waits; no deferred catch-up.
        assert_eq!(
            next_pull(deadline, deadline, period),
            (deadline + period, period)
        );
    }
}
