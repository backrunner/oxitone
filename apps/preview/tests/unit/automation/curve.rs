use super::*;
use oxitone_transport::EvalContext;
fn p(beat: f64, value: f64) -> AutomationPoint {
    AutomationPoint {
        beat,
        value,
        curve: None,
    }
}
#[test]
fn handles_do_not_cross_neighbors_or_escape_the_edited_range() {
    let mut curve = EditableCurve {
        start: 2.,
        end: 6.,
        points: vec![p(2., 0.), p(3., 0.5), p(6., 1.)],
    };
    move_point(&mut curve, 1, 9., -2.);
    assert!(curve.points[1].beat < 6.);
    assert_eq!(curve.points[1].value, 0.);
    move_point(&mut curve, 0, -3., 2.);
    assert_eq!(curve.points[0], p(2., 1.));
}
#[test]
fn tension_uses_the_native_bezier_evaluator_and_keeps_endpoints() {
    let mut points = vec![p(0., 0.2), p(4., 0.8)];
    bend_segment(&mut points, 0, 0.2);
    let compiled = compiled_points(&points).unwrap();
    assert!((compiled.value_at(0., &EvalContext::default()) - 0.2).abs() < 1e-8);
    assert_eq!(compiled.value_at(4., &EvalContext::default()), 0.8);
    assert!(compiled.value_at(2., &EvalContext::default()) > 0.6);
}
