use super::handles;

#[test]
fn loop_and_one_shot_bind_every_knot_to_the_audible_phase() {
    let points = [0., 1., 0.5, -1.];
    for once in [false, true] {
        let knots = handles("lfo4", &points, once, 1);
        assert_eq!(
            knots.last().unwrap().position.0,
            if once { 1. } else { 0.75 }
        );
        for linear in [false, true] {
            let curve = oxitone_instruments::wavetable::preview_drawn_lfo(&points, once, linear);
            for (i, marker) in knots.iter().enumerate() {
                let (x, y) = marker.position;
                let axis = marker.y.as_ref().unwrap();
                assert_eq!(axis.parameter, format!("lfo4.point{}", i + 1));
                assert_eq!(axis.range.value(f64::from(1. - y)), f64::from(points[i]));
                assert_eq!(curve[(x * 192.).round() as usize], points[i]);
            }
        }
    }
}
