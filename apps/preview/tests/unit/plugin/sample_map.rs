use super::BankPage;
use crate::plugin::plot::{dispatch::build, tests::details};

#[test]
fn every_assignment_is_reachable_and_resizing_keeps_the_selected_slot_in_view() {
    for width in [280., 438., 719., 1034., 1120.] {
        for count in 1..=256 {
            let first = BankPage::new(width, count, 0);
            let mut anchor = 0;
            for i in 0..first.pages {
                let page = BankPage::new(width, count, anchor);
                assert_eq!(page.number, i);
                assert_eq!(page.start, anchor);
                assert!(page.end <= count && page.start < page.end);
                let last = BankPage::new(438., count, page.end - 1);
                assert!(last.start < page.end && page.end <= last.end);
                let next = BankPage::new(width, count, page.adjacent(true));
                assert_eq!(next.adjacent(false), page.start);
                anchor = next.start;
            }
            assert_eq!(anchor, 0);
            assert!(BankPage::new(width, count, usize::MAX).start < count);
        }
    }
}

#[test]
fn shared_pad_resources_are_one_target_in_source_order_even_with_double_digit_ids() {
    let engine = crate::engine::tests::engine();
    let project = engine.current.unwrap();
    let mut d = details(oxitone_instruments::drumkit::descriptor().clone());
    let regions = ["pad_2", "pad_10", "pad_2"]
        .iter()
        .enumerate()
        .map(|(i, key)| {
            serde_json::json!({"resource":key,"keyRange":[i+36,i+36],
            "rootKey":i+36,"role":"kick","velocityRange":[1,127]})
        })
        .collect::<Vec<_>>();
    d.state = Some(serde_json::json!({"regions":regions}));
    d.resources = vec![
        ("pad_10".into(), "s2".into()),
        ("pad_2".into(), "s1".into()),
    ];
    let plots = build(&d, &project);
    let map = plots[0].keyboard.as_ref().unwrap();
    assert_eq!((map.first, map.last), (36, 38));
    assert_eq!(map.assignment, vec![0, 1, 0]);
    assert_eq!(map.slots[0].key, "pad_2");
    assert_eq!(map.slots[1].key, "pad_10");
    assert_eq!(map.slots[0].uses, 2);
    assert!(map.slots[0]
        .describe()
        .contains("Changes apply to 2 linked zones"));
    assert!(plots[1].keyboard.is_none());
}
