use super::by_order;

#[test]
fn follows_builder_order_and_keeps_unknown_items_stable() {
    // Canonical order sorts "trk_10…" before "trk_2…" although it was created later.
    let canonical = ["trk_10a", "trk_2b", "trk_9c", "trk_new"];
    let order = ["trk_2b".to_string(), "trk_9c".into(), "trk_10a".into()];
    let sorted = by_order(&canonical, &order, |s| s);
    assert_eq!(sorted, [&"trk_2b", &"trk_9c", &"trk_10a", &"trk_new"]);
    let empty = by_order(&canonical, &[], |s| s);
    assert_eq!(empty, canonical.iter().collect::<Vec<_>>());
}
