use super::{destination, gap};
use gpui::{point, px, size, Bounds};

fn rows(count: usize) -> Vec<Bounds<gpui::Pixels>> {
    (0..count)
        .map(|i| Bounds::new(point(px(0.), px(i as f32 * 20.)), size(px(80.), px(18.))))
        .collect()
}

#[test]
fn gap_counts_slot_centres_above_the_pointer() {
    let slots = rows(3);
    assert_eq!(gap(&slots, px(-5.)), 0);
    assert_eq!(gap(&slots, px(8.)), 0);
    assert_eq!(gap(&slots, px(10.)), 1);
    assert_eq!(gap(&slots, px(31.)), 2);
    assert_eq!(gap(&slots, px(200.)), 3);
}

#[test]
fn gaps_beside_the_source_keep_the_order() {
    assert_eq!(destination(1, 1), None);
    assert_eq!(destination(1, 2), None);
    assert_eq!(destination(1, 0), Some(0));
    assert_eq!(destination(1, 3), Some(2));
    assert_eq!(destination(0, 3), Some(2));
    assert_eq!(destination(2, 0), Some(0));
}
