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
