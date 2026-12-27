use super::*;

#[test]
fn residual_preserves_quiet_stems_across_cancellation_in_delivery_order() {
    let tiny = 2f32.powi(-26);
    let groups = HashMap::from([
        ("first", vec![1., -1.]),
        ("middle", vec![tiny, tiny]),
        ("last", vec![-1., 1.]),
    ]);
    let order = ["first", "middle", "last", "FX / Other"];
    let all = finish_groups(groups.clone(), &order, &[0., 0.], false, true).unwrap();
    assert_eq!(all.last().unwrap().pcm_stereo_ch_first, [-tiny, -tiny]);
    let trimmed = finish_groups(groups, &order, &[0., 0.], true, true).unwrap();
    assert_eq!(trimmed.len(), 2);
    assert_eq!(residual(&[0., 0.], &trimmed), [0., 0.]);
}

#[test]
fn a_pruned_fx_stem_is_absorbed_by_the_last_delivered_part() {
    let groups = HashMap::from([("a", vec![0.5, -0.5]), ("b", vec![0.25, 0.25])]);
    let mix = [0.75001, -0.25001];
    let active = finish_groups(groups, &["a", "b"], &mix, true, true).unwrap();
    assert_eq!(active.len(), 2);
    assert_eq!(residual(&mix, &active), [0., 0.]);
    assert!(finish_groups(HashMap::new(), &["missing"], &mix, true, true).is_err());
}
