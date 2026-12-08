use super::*;

#[test]
fn time_handles_follow_pointer_without_rescaling_other_segments() {
    let before = [0.1, 0.4, 0.6, 0.3];
    let axis = TimeAxis::new(before);
    let initial = axis.points(before);
    assert!((initial[4].0 - 0.8).abs() < 1e-6);
    for (parameter, node) in [(0, 1), (1, 2), (3, 4)] {
        let mut values = before;
        values[parameter] += axis.end * 0.05;
        let after = axis.points(values);
        assert!((after[node].0 - initial[node].0 - 0.05).abs() < 1e-6);
        if parameter == 3 {
            assert_eq!(
                &after[..4],
                &initial[..4],
                "Release must not move earlier segments"
            );
        }
    }
    let empty = TimeAxis::new([0., 0., 0., 0.]);
    assert!(empty
        .points([0.; 4])
        .iter()
        .all(|(x, y)| x.is_finite() && y.is_finite()));
}
