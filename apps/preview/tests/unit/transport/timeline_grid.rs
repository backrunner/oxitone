use super::*;
use oxitone_core::wire::TimeSignatureSegment;

fn map(segments: &[(u32, u32, u32)]) -> CompiledTimeSignatureMap {
    let segments: Vec<_> = segments
        .iter()
        .map(
            |&(start_bar, numerator, denominator)| TimeSignatureSegment {
                start_bar,
                numerator,
                denominator,
            },
        )
        .collect();
    oxitone_transport::timesig::TimeSignatureMap::compile(&segments).unwrap()
}

fn bars(grid: &TimelineGrid) -> Vec<(f32, u32, bool)> {
    grid.lines
        .iter()
        .filter_map(|l| match l.line {
            Line::Bar { number, labeled } => Some((l.x, number, labeled)),
            Line::Beat => None,
        })
        .collect()
}

#[test]
fn four_four_bars_and_beats_at_comfortable_zoom() {
    let grid = timeline(&map(&[(1, 4, 4)]), 20., 0., 330., 64.);
    let bars = bars(&grid);
    assert_eq!(bars[0], (0., 1, true));
    assert_eq!(bars[1], (80., 2, true));
    assert_eq!(bars.len(), 5);
    let beats = grid.lines.iter().filter(|l| l.line == Line::Beat).count();
    assert_eq!(beats, 15);
    assert_eq!(grid.bands[0], Band { x: 80., width: 80. });
}

#[test]
fn zoomed_out_labels_use_power_of_two_strides_and_hide_beats() {
    let grid = timeline(&map(&[(1, 4, 4)]), 2., 0., 2000., 4000.);
    assert!(grid.lines.iter().all(|l| l.line != Line::Beat));
    let labeled: Vec<_> = bars(&grid).into_iter().filter(|b| b.2).collect();
    assert_eq!(labeled[1].1 - labeled[0].1, 8);
    assert!(labeled.windows(2).all(|w| w[1].0 - w[0].0 >= LABEL_SPACING));
}

#[test]
fn follows_meter_changes_and_scrolled_ranges() {
    let grid = timeline(&map(&[(1, 4, 4), (3, 3, 4)]), 20., 150., 400., 64.);
    let bars = bars(&grid);
    assert_eq!(bars[0].1, 2);
    assert!(bars.iter().any(|&(x, number, _)| number == 4 && x == 220.));
    assert!(bars.iter().any(|&(x, number, _)| number == 5 && x == 280.));
}

#[test]
fn stops_at_the_timeline_end() {
    let grid = timeline(&map(&[(1, 4, 4)]), 20., 0., 10_000., 8.);
    assert_eq!(bars(&grid).last().unwrap().1, 3);
}
