use super::{plan, Entry, ROW, SOURCE, TALL};

#[test]
fn everything_fits_in_a_tall_strip() {
    let p = plan(SOURCE, &[ROW, TALL], true, 2, 400.);
    assert_eq!(p.well, [Entry::Insert(0), Entry::Insert(1), Entry::Add]);
    assert_eq!(p.sends, 2);
}

#[test]
fn rack_bound_covers_all_wrapped_rows_and_send_labels() {
    for editable in [false, true] {
        for inserts in 0..8 {
            for sends in 0..8 {
                let h = super::height_bound(TALL, inserts, editable, sends);
                let p = plan(TALL, &vec![TALL; inserts], editable, sends, h);
                assert_eq!(p.well.len(), inserts + usize::from(editable));
                assert!(!p.well.contains(&Entry::More));
                assert_eq!(p.sends, sends);
            }
        }
    }
}

#[test]
fn overflowing_inserts_collapse_and_hide_add() {
    // 3 inset + 22 source + 4 gap + 2 border leave 66 px: two rows and "+N".
    let p = plan(SOURCE, &[ROW, ROW, ROW], true, 2, 97.);
    assert_eq!(p.well, [Entry::Insert(0), Entry::Insert(1), Entry::More]);
    assert_eq!(p.sends, 0);
    let p = plan(SOURCE, &[TALL, ROW], true, 0, 77.);
    assert_eq!(p.well, [Entry::More]);
}

#[test]
fn measuring_only_a_prefix_keeps_the_first_hidden_slot() {
    let heights = [ROW, TALL, ROW].repeat(320);
    for height in [48., 78., 122., 356., 800.] {
        let prefix = &heights[..super::measurement_limit(height)];
        for editable in [true, false] {
            assert_eq!(
                plan(SOURCE, prefix, editable, 3, height),
                plan(SOURCE, &heights, editable, 3, height)
            );
        }
    }
}

#[test]
fn empty_read_only_buses_have_no_fx_area() {
    let p = plan(SOURCE, &[], false, 1, 64.);
    assert!(p.well.is_empty());
    assert_eq!(p.sends, 1);
}

#[test]
fn shortest_rack_keeps_the_first_insert_even_with_a_two_line_source() {
    for height in [SOURCE, TALL] {
        let p = plan(height, &[ROW, ROW, ROW], true, 0, 78.);
        assert_eq!(p.well, [Entry::Insert(0), Entry::More]);
    }
}

#[test]
fn sends_need_their_label_and_a_full_row() {
    assert_eq!(
        plan(SOURCE, &[], false, 3, 3. + SOURCE + 4. + 15. + 19.).sends,
        0
    );
    assert_eq!(
        plan(SOURCE, &[], false, 3, 3. + SOURCE + 4. + 15. + 20.).sends,
        1
    );
    assert_eq!(
        plan(SOURCE, &[], false, 3, 3. + SOURCE + 4. + 15. + 43.).sends,
        2
    );
}
