use super::*;

fn parse(args: &[&str]) -> Args {
    parse_args(args.iter().map(|s| s.to_string()))
}

#[test]
fn explicit_rate_selects_simulation_without_rounding_or_flag_order_dependence() {
    assert_eq!(
        parse(&["--simulated"]).simulated_rate,
        Some(f64::from(SAMPLE_RATE))
    );
    for argv in [
        &["--simulated-rate", "47999.75"][..],
        &["--simulated", "--simulated-rate", "47999.75"],
        &["--simulated-rate", "47999.75", "--simulated"],
    ] {
        assert_eq!(parse(argv).simulated_rate, Some(47_999.75));
    }
}

#[test]
fn invalid_simulated_clocks_are_rejected_during_parsing() {
    for rate in ["0", "-1", "7999", "384001", "NaN", "inf", "invalid"] {
        assert!(std::panic::catch_unwind(|| parse(&["--simulated-rate", rate])).is_err());
    }
}

#[test]
fn render_ahead_uses_the_session_default_and_sdk_limits() {
    assert_eq!(parse(&["--simulated"]).config.render_ahead_blocks, 4);
    for n in [2, 4, 8, 16] {
        let args = parse(&["--render-ahead-blocks", &n.to_string(), "--simulated"]);
        assert_eq!(args.config.render_ahead_blocks, n);
    }
    for n in ["0", "1", "17", "2.5", "-1"] {
        assert!(std::panic::catch_unwind(|| parse(&["--render-ahead-blocks", n])).is_err());
    }
}

#[test]
fn jitter_is_never_silently_ignored_on_a_real_device() {
    let args = parse(&["--jitter", "0.01:6:31", "--simulated-rate", "44100"]);
    assert_eq!(args.jitter.unwrap().max_extra_periods, 6.);
    assert!(std::panic::catch_unwind(|| parse(&["--jitter", "0.01:6:31"])).is_err());
    for value in ["2:1:1", "-1:1:1", "NaN:1:1", "1:-1:1", "1:inf:1"] {
        assert!(std::panic::catch_unwind(|| parse(&["--simulated", "--jitter", value])).is_err());
    }
}
