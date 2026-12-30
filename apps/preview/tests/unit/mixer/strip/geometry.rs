use super::*;
use crate::mixer::{
    inserts::rack_plan::{plan, SOURCE},
    strip::scale::travel,
};

#[test]
fn revealing_slots_never_shortens_the_fader_during_resize() {
    for source in [SOURCE, TALL] {
        let range = |height: f32| {
            let g = Geometry::fit(height, source, true, [(32, 5)].into_iter());
            assert!(g.rack >= source + INSET);
            assert_eq!(g.height, height.max(MINIMUM));
            travel(g.meter)
        };
        assert!(range(MINIMUM) >= 78.);
        assert!(range(315.) > 104.);
        assert!(range(470.) > 200.);
        assert!(range(800.) > 400.);
        assert!(range(1050.) > range(800.) + 160.);
        let mut last = range(0.);
        for height in 180..=1100 {
            let next = range(height as f32);
            assert!(next >= last, "travel regressed at {height}");
            last = next;
        }
    }
}

#[test]
fn short_chains_return_unused_space_to_the_bank_without_losing_a_send() {
    let fit = |rows: &[(usize, usize)]| Geometry::fit(800., SOURCE, true, rows.iter().copied());
    let simple = fit(&[(0, 0), (0, 1)]);
    let full = fit(&[(0, 2), (9, 0)]);
    assert!(simple.meter > full.meter + 100.);
    assert_eq!(plan(SOURCE, &[], true, 1, simple.rack).sends, 1);
    let wrapped = fit(&[(1, 0), (2, 1), (0, 0)]);
    let contents = plan(SOURCE, &[TALL, TALL], true, 1, wrapped.rack);
    assert_eq!(contents.well.len(), 3);
    assert_eq!(contents.sends, 1);
}
