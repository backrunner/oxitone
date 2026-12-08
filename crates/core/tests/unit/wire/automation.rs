use super::*;

#[test]
fn chance_requires_exactly_one_selector() {
    let base = ChanceSpec {
        probability: 0.5,
        seed: 1,
        smooth_beats: None,
        random_phase: None,
        rate: None,
        interval_beats: None,
    };
    assert!(base.validate().is_err());
    let both = ChanceSpec {
        rate: Some(2.0),
        interval_beats: Some(Beat::new(1, 2).unwrap()),
        ..base.clone()
    };
    assert_eq!(
        both.validate().unwrap_err().code,
        codes::AUTOMATION_CHANCE_FREQUENCY
    );
    let ok = ChanceSpec {
        rate: Some(2.0),
        ..base
    };
    assert!(ok.validate().is_ok());
}
