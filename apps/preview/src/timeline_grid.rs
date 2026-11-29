//! Pure bar/beat grid for the Playlist ruler and lanes, following the compiled meter map.
use oxitone_core::Beat;
use oxitone_transport::timesig::CompiledTimeSignatureMap;

/// Minimum horizontal spacing for drawn beat lines and bar labels.
const BEAT_SPACING: f32 = 10.;
const LABEL_SPACING: f32 = 34.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line {
    /// A bar line; `labeled` bars carry a number in the ruler.
    Bar {
        number: u32,
        labeled: bool,
    },
    Beat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLine {
    pub x: f32,
    pub line: Line,
}

/// Alternating bar groups used for subtle background banding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub x: f32,
    pub width: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimelineGrid {
    pub lines: Vec<GridLine>,
    pub bands: Vec<Band>,
}

/// Lines and shaded bar groups inside the visible pixel range `[left, right]` at `zoom`
/// pixels per beat. Bars are labeled every 1, 2, 4, 8 … bars so labels never collide.
pub fn timeline(
    map: &CompiledTimeSignatureMap,
    zoom: f32,
    left: f32,
    right: f32,
    end_beat: f64,
) -> TimelineGrid {
    let mut grid = TimelineGrid::default();
    if zoom <= 0. || right <= left {
        return grid;
    }
    let first_beat = f64::from(left.max(0.) / zoom);
    let last_beat = f64::from(right / zoom).min(end_beat);
    let start = Beat::from_f64(first_beat).unwrap_or(Beat::ZERO);
    let (mut bar, _) = map.beat_to_bar_beat(start);
    let bar_length = |bar: u32| -> f64 {
        let a = map.bar_beat_to_beat(bar, Beat::ZERO);
        let b = map.bar_beat_to_beat(bar + 1, Beat::ZERO);
        match (a, b) {
            (Ok(a), Ok(b)) => (b.to_f64() - a.to_f64()).max(1e-6),
            _ => 4.,
        }
    };
    let typical = bar_length(bar) as f32 * zoom;
    let mut stride = 1_u32;
    while typical * stride as f32 + 0.001 < LABEL_SPACING && stride < 1 << 16 {
        stride *= 2;
    }
    // Align to the stride so labels and bands keep their phase while scrolling.
    bar = ((bar - 1) / stride) * stride + 1;
    for _ in 0..4096 {
        let Ok(at) = map.bar_beat_to_beat(bar, Beat::ZERO) else {
            break;
        };
        let at = at.to_f64();
        if at > last_beat {
            break;
        }
        let length = bar_length(bar);
        let x = at as f32 * zoom;
        let group = (bar - 1) / stride;
        if (bar - 1) % stride == 0 && group % 2 == 1 {
            grid.bands.push(Band {
                x,
                width: (length * f64::from(stride)) as f32 * zoom,
            });
        }
        grid.lines.push(GridLine {
            x,
            line: Line::Bar {
                number: bar,
                labeled: (bar - 1) % stride == 0,
            },
        });
        if zoom >= BEAT_SPACING {
            let mut beat = 1.;
            while beat < length - 1e-9 {
                grid.lines.push(GridLine {
                    x: (at + beat) as f32 * zoom,
                    line: Line::Beat,
                });
                beat += 1.;
            }
        }
        bar += 1;
    }
    grid
}

#[cfg(test)]
mod tests {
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
}
