use super::{loop_marks, spans, PatternPreview, Placement};

fn painted(preview: &PatternPreview, scale: f64, local: (f64, f64)) -> Vec<Vec<(f32, f32)>> {
    let place = Placement {
        x: move |beat: f64| (beat * scale) as f32,
        local,
        window: local,
        scale,
    };
    let rows = preview.rows.iter().map(|row| {
        let mut out = Vec::new();
        spans(preview, row, &place, |a, b| out.push((a, b)));
        out
    });
    rows.collect()
}

#[test]
fn repeats_follow_the_pattern_length_and_stop_at_the_clip_end() {
    let preview = PatternPreview::build(2., [(60, 0., 1.), (64, 1.5, 3.)].into_iter());
    // 10 px per beat, clip of 5 beats: repeats at 0, 2 and 4 (cut at 5).
    let rows = painted(&preview, 10., (0., 5.));
    assert_eq!(rows[0], vec![(15., 29.5), (35., 49.5)]);
    assert_eq!(rows[1], vec![(0., 9.5), (20., 29.5), (40., 49.5)]);
}

#[test]
fn trimmed_window_keeps_the_original_repeat_phase() {
    let preview = PatternPreview::build(2., [(60, 0., 0.5)].into_iter());
    let place = Placement {
        x: |beat: f64| (beat * 10.) as f32,
        local: (-1., 2.),
        window: (0., 2.),
        scale: 10.,
    };
    let mut bars = Vec::new();
    spans(&preview, &preview.rows[0], &place, |a, b| bars.push((a, b)));
    assert_eq!(bars, vec![(10., 14.5)]);
}

#[test]
fn loop_marks_sit_on_visible_repeat_boundaries_when_repeats_are_wide() {
    let marks = |scale: f64, window: (f64, f64)| {
        let place = Placement {
            x: move |beat: f64| (beat * scale) as f32,
            local: (0., 5.),
            window,
            scale,
        };
        let mut out = Vec::new();
        loop_marks(2., &place, |x| out.push(x));
        out
    };
    assert_eq!(marks(10., (0., 5.)), vec![20., 40.]);
    assert_eq!(marks(10., (2.5, 5.)), vec![40.]);
    assert!(marks(5., (0., 5.)).is_empty());
}

#[test]
fn dense_zoomed_out_rows_merge_into_few_bars() {
    let notes = (0..64).map(|i| (60, f64::from(i) / 16., f64::from(i) / 16. + 0.05));
    let preview = PatternPreview::build(4., notes);
    // 1024 notes at 2 px/beat: one bar per repeat; repeats keep their sub-pixel gap.
    let rows = painted(&preview, 2., (0., 64.));
    assert_eq!(rows[0].len(), 16);
    assert_eq!(rows[0][1].0, 8.);
    // Repeats narrower than a bar read as one continuous bar per row.
    let tiny = PatternPreview::build(1., [(60, 0.5, 0.6)].into_iter());
    assert_eq!(painted(&tiny, 1., (0., 400.)), vec![vec![(0.5, 399.5)]]);
}
