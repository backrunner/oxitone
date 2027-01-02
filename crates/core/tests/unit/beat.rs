use super::*;

#[test]
fn reduces_on_construction() {
    let b = Beat::new(2, 4).unwrap();
    assert_eq!((b.numerator(), b.denominator()), (1, 2));
}

#[test]
fn arithmetic_stays_reduced() {
    let half = Beat::new(1, 2).unwrap();
    let third = Beat::new(1, 3).unwrap();
    assert_eq!(half.checked_add(third).unwrap(), Beat::new(5, 6).unwrap());
    assert_eq!(half.checked_sub(third).unwrap(), Beat::new(1, 6).unwrap());
    assert_eq!(half.checked_mul(third).unwrap(), Beat::new(1, 6).unwrap());
}

#[test]
fn nearest_arithmetic_rounds_what_does_not_fit() {
    let third = Beat::new(1, 3).unwrap();
    let fine = Beat::new(4_294_967_291, 4_294_967_290).unwrap();
    assert!(fine.checked_add(third).is_err() && fine.checked_sub(third).is_err());
    let sum = fine.nearest_add(third).unwrap().to_f64();
    assert!((sum - fine.to_f64() - third.to_f64()).abs() < 1e-15);
    let difference = fine.nearest_sub(third).unwrap().to_f64();
    assert!((difference - fine.to_f64() + third.to_f64()).abs() < 1e-15);
    // Sums that fit stay exact, and time never runs backwards.
    assert_eq!(third.nearest_add(third).unwrap(), Beat::new(2, 3).unwrap());
    assert!(third.nearest_sub(fine).is_err());
}

#[test]
fn f64_round_trip() {
    for (num, den) in [(0, 1), (1, 2), (1, 3), (15, 4), (1, 25)] {
        let b = Beat::new(num, den).unwrap();
        let back = Beat::from_f64(b.to_f64()).unwrap();
        assert_eq!(back, b, "{num}/{den}");
    }
}

#[test]
fn approximates_non_terminating_decimals() {
    assert_eq!(Beat::from_f64(0.1).unwrap(), Beat::new(1, 10).unwrap());
}

#[test]
fn rejects_invalid_values() {
    assert!(Beat::new(-1, 2).is_err());
    assert!(Beat::new(1, 0).is_err());
    assert!(Beat::from_f64(f64::NAN).is_err());
    assert!(Beat::from_f64(-0.5).is_err());
}

#[test]
fn serde_shape_matches_wire() {
    let b = Beat::new(3, 8).unwrap();
    let json = serde_json::to_string(&b).unwrap();
    assert_eq!(json, r#"{"numerator":3,"denominator":8}"#);
    let back: Beat = serde_json::from_str(&json).unwrap();
    assert_eq!(back, b);
}
