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
