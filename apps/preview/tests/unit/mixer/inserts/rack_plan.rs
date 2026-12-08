use super::{plan, Entry, ROW, SOURCE, TALL};

#[test]
fn everything_fits_in_a_tall_strip() {
    let p = plan(Some(SOURCE), &[ROW, TALL], true, 2, 400.);
    assert_eq!(p.well, [Entry::Insert(0), Entry::Insert(1), Entry::Add]);
    assert_eq!(p.sends, 2);
}

#[test]
fn overflowing_inserts_collapse_and_hide_add() {
    // 4 inset + 22 source + 7 gap + 15 label + 2 border leave 62 px: two rows and "+N".
    let p = plan(Some(SOURCE), &[ROW, ROW, ROW], true, 2, 112.);
    assert_eq!(p.well, [Entry::Insert(0), Entry::Insert(1), Entry::More(1)]);
    assert_eq!(p.sends, 0);
    let p = plan(Some(SOURCE), &[TALL, ROW], true, 0, 92.);
    assert_eq!(p.well, [Entry::More(2)]);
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
