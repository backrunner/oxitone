use super::{stable_sort_by, stable_sort_by_key, stable_sort_indices};

#[test]
fn stable_sort_by_preserves_order_of_equal_elements() {
    let mut items = vec![
        (2, "a"),
        (1, "b"),
        (2, "c"),
        (0, "d"),
        (1, "e"),
        (2, "f"),
        (0, "g"),
    ];
    stable_sort_by(&mut items, |a, b| a.0.cmp(&b.0));
    assert_eq!(
        items,
        vec![
            (0, "d"),
            (0, "g"),
            (1, "b"),
            (1, "e"),
            (2, "a"),
            (2, "c"),
            (2, "f"),
        ]
    );
}

#[test]
fn stable_sort_by_key_handles_empty_singleton_and_cycles() {
    let mut empty: Vec<i32> = Vec::new();
    stable_sort_by_key(&mut empty, |x| *x);
    assert!(empty.is_empty());

    let mut single = vec![42];
    stable_sort_by_key(&mut single, |x| *x);
    assert_eq!(single, vec![42]);

    let mut reversed = vec![5, 4, 3, 2, 1, 0];
    stable_sort_by_key(&mut reversed, |x| *x);
    assert_eq!(reversed, vec![0, 1, 2, 3, 4, 5]);
}

#[test]
fn stable_sort_indices_orders_indices_stably() {
    let values = [30, 10, 20, 10, 30];
    let mut order = vec![0, 1, 2, 3, 4];
    stable_sort_indices(&mut order, &mut |a, b| values[a].cmp(&values[b]));
    assert_eq!(order, vec![1, 3, 2, 0, 4]);
}
