use super::{deflection, reading, Scale, FLOOR_DB, MARKS};
use gpui::{px, size, Bounds};

#[test]
fn printed_marks_are_ordered_and_the_needle_stops_at_both_ends() {
    let marks = MARKS.map(|(db, _)| deflection(db));
    assert!(marks.windows(2).all(|pair| pair[1] - pair[0] > 0.05));
    assert_eq!(marks[0], 0.);
    assert!(deflection(12.) <= 1.02 && deflection(-90.) >= -0.02);
}
#[test]
fn signed_readings_distinguish_silence_from_the_mechanical_floor() {
    for (value, name) in MARKS {
        assert_eq!(value, name.replace('−', "-").parse::<f32>().unwrap());
    }
    assert_eq!(reading(-120., -120.), "−∞");
    assert_eq!(reading(-48., FLOOR_DB), "≤−48");
    assert_eq!(reading(-6.25, FLOOR_DB), "−6.2");
    assert_eq!(reading(-0.01, FLOOR_DB), "0.0");
    assert_eq!(reading(2.34, -120.), "+2.3");
}
#[test]
fn scale_fits_the_glass_before_the_value_row() {
    for (width, height) in [(293., 104.), (308., 190.), (408., 232.)] {
        let at = Bounds::new(Default::default(), size(px(width), px(height)));
        let scale = Scale::new(at);
        for (value, _) in MARKS {
            let p = scale.spot(deflection(value), 18.);
            assert!(p.x >= px(12.) && p.x < px(width - 6.));
            assert!(p.y >= px(6.) && p.y < px(height - 6.));
        }
    }
}
