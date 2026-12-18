use super::segments;

#[test]
fn short_term_warmup_and_silence_do_not_join_unrelated_history() {
    let gap = f32::NEG_INFINITY;
    let readings = [
        (-9., gap),
        (-12., gap),
        (gap, gap),
        (-24., -9.),
        (-30., -12.),
    ];
    let momentary = segments(&readings, 50, 48., false);
    let short = segments(&readings, 50, 48., true);
    assert_eq!(momentary.len(), 2);
    assert_eq!(short.len(), 1);
    assert_eq!(momentary[1][1], (1., 0.625));
    assert_eq!(short[0][1], (1., 0.25));
    assert!((momentary[0][0].0 - 0.92).abs() < 1e-6);
}
