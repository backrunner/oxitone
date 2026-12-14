use super::{plan, Entry, ROW, SOURCE, TALL};

#[test]
fn everything_fits_in_a_tall_strip() {
    let p = plan(Some(SOURCE), &[ROW, TALL], true, 2, 400.);
    assert_eq!(p.well, [Entry::Insert(0), Entry::Insert(1), Entry::Add]);
    assert_eq!(p.sends, 2);
}

#[test]
fn overflowing_inserts_collapse_and_hide_add() {
    // 4 inset + 22 source + 7 gap + 2 border leave 62 px: two rows and "+N".
    let p = plan(Some(SOURCE), &[ROW, ROW, ROW], true, 2, 97.);
    assert_eq!(p.well, [Entry::Insert(0), Entry::Insert(1), Entry::More]);
    assert_eq!(p.sends, 0);
    let p = plan(Some(SOURCE), &[TALL, ROW], true, 0, 77.);
    assert_eq!(p.well, [Entry::More]);
}

#[test]
fn measuring_only_a_prefix_keeps_the_first_hidden_slot() {
    let heights = [ROW, TALL, ROW].repeat(320);
    for height in [48., 78., 122., 356., 800.] {
        let prefix = &heights[..super::measurement_limit(height)];
        for editable in [true, false] {
            assert_eq!(
                plan(None, prefix, editable, 3, height),
                plan(None, &heights, editable, 3, height)
            );
        }
    }
}

#[test]
fn empty_read_only_buses_have_no_fx_area() {
    let p = plan(None, &[], false, 1, 60.);
    assert!(p.well.is_empty());
    assert_eq!(p.sends, 1);
}

#[test]
fn sends_need_their_label_and_a_full_row() {
    assert_eq!(plan(None, &[], false, 3, 4. + 15. + 19.).sends, 0);
    assert_eq!(plan(None, &[], false, 3, 4. + 15. + 20.).sends, 1);
    assert_eq!(plan(None, &[], false, 3, 4. + 15. + 43.).sends, 2);
}
