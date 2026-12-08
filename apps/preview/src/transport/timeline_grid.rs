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
#[path = "../../tests/unit/transport/timeline_grid.rs"]
mod tests;
