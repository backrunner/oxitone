use super::{summarize, Clip, Pan, ResourceKind, COLUMNS, ROWS};
use gpui::{point, px, size, Bounds};

#[test]
fn overview_preserves_source_order_and_bounds_dense_sessions() {
    let order = (0..130).map(|i| format!("track-{i}")).collect::<Vec<_>>();
    let clips: Vec<_> = (0..50_000)
        .map(|i| Clip {
            kind: ResourceKind::Pattern,
            id: i.to_string(),
            resource: "notes".into(),
            track: order[i % order.len()].clone(),
            start: (i % 8000) as f64,
            length: 0.01,
            source_offset: 0.,
            enabled: i % 2 == 0,
        })
        .collect();
    let spans = summarize(&order, &clips, 8000.);
    assert!(spans.len() <= ROWS * COLUMNS);
    assert!(spans
        .iter()
        .any(|s| s.row == 0 && s.start == 0 && s.style.track == 0));
    assert!(spans.iter().any(|s| s.row == 7 && s.end == COLUMNS));
    assert!(summarize(&[], &clips, 8000.).is_empty());
}

#[test]
fn cue_and_pan_use_the_same_origin_and_clamp_both_ends() {
    let area = Bounds::new(point(px(40.), px(0.)), size(px(200.), px(24.)));
    let pan = Pan::new(140., area, 2000., -300., 20.);
    assert_eq!(pan.target / pan.zoom, 50.);
    assert_eq!(pan.offset_for(150., 800.), -400.);
    assert_eq!(pan.offset_for(0., 800.), 0.);
    assert_eq!(pan.offset_for(240., 800.), -800.);
}
