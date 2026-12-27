use super::*;

#[test]
fn compact_groups_follow_model_heads_when_kit_is_omitted() {
    let instruments = active_mega_instruments();
    for mode in [StemMode::TwelveStem, StemMode::SixteenStem] {
        let plan = GroupPlan::new(&instruments, mode).unwrap();
        let kit = mode == StemMode::SixteenStem;
        assert_eq!(plan.names.contains(&"Toms"), kit);
        let expected = VOCAL_GROUPS
            .iter()
            .chain(DRUM_KIT_GROUPS.iter().filter(|_| kit))
            .chain(OTHER_MELODIC_GROUPS);
        assert_eq!(plan.names.len(), expected.clone().count());
        for (i, &(name, members)) in expected.enumerate() {
            assert_eq!(plan.names[i], name);
            let heads: Vec<_> = plan.folds[i]
                .iter()
                .map(|&k| instruments[plan.active[k]])
                .collect();
            assert_eq!(heads, members);
        }
    }
    assert!(GroupPlan::new(&instruments[1..], StemMode::SixteenStem).is_err());
}
