//! Targets whose 0..1 lane value is not linear in the imported output: imported segments become
//! Bezier pieces short enough to follow the scale.

use oxitone_core::wire::{AutomationPoint, Curve};
use oxitone_core::{Beat, OxitoneError};
use oxitone_transport::{bpm_to_normalized, TEMPO_MAX_BPM, TEMPO_MIN_BPM};

use super::automation_curve::{segment_handles, OutputPoint};
use crate::ir::FaderLaw;

/// Largest tempo ratio one piece may span; it keeps the BPM error below 0.01%.
const MAX_TEMPO_RATIO: f64 = 1.25;
/// Largest fader travel one piece may span; it keeps the level error below 0.01 dB.
const MAX_FADER_TRAVEL: f64 = 0.32;
const MAX_SPLITS: u32 = 8;

#[derive(Debug, Clone, Copy)]
pub(super) enum LaneScale {
    /// Output in BPM; lane values are logarithmic.
    Tempo,
    /// Output is a fader position; lane values are linear gain, and 1 is `max_gain`.
    Level { law: FaderLaw, max_gain: f64 },
}

impl LaneScale {
    /// Append `curve`, starting at `base`, holding its last value.
    pub fn push_curve(
        self,
        curve: &[OutputPoint],
        base: Beat,
        points: &mut Vec<AutomationPoint>,
    ) -> Result<(), OxitoneError> {
        for pair in curve.windows(2) {
            self.push_segment(&pair[0], &pair[1], base, points)?;
        }
        if let Some(last) = curve.last() {
            points.push(self.held_point(base.checked_add(last.beat)?, last.value));
        }
        Ok(())
    }

    pub fn held_point(self, beat: Beat, output: f64) -> AutomationPoint {
        AutomationPoint {
            beat,
            value: self.lane_value(output),
            curve: Some(Curve::Step {}),
        }
    }

    fn lane_value(self, output: f64) -> f64 {
        match self {
            Self::Tempo => bpm_to_normalized(output),
            Self::Level { law, max_gain } => (law.gain(output) / max_gain).clamp(0.0, 1.0),
        }
    }

    /// Lane value of a Bezier handle at `handle`, tangent to the scale at `anchor`.
    fn handle_value(self, anchor: f64, handle: f64) -> f64 {
        let (anchor, slope) = match self {
            Self::Tempo => {
                let anchor = anchor.max(TEMPO_MIN_BPM);
                let slope = 1.0 / (anchor * (TEMPO_MAX_BPM / TEMPO_MIN_BPM).ln());
                (anchor, slope)
            }
            Self::Level { law, max_gain } => (anchor, law.slope(anchor) / max_gain),
        };
        (self.lane_value(anchor) + (handle - anchor) * slope).clamp(0.0, 1.0)
    }

    fn needs_split(self, start: f64, end: f64) -> bool {
        let (low, high) = (start.min(end), start.max(end));
        match self {
            Self::Tempo => {
                let enters_range = low < TEMPO_MIN_BPM && high > TEMPO_MIN_BPM;
                enters_range || high.max(TEMPO_MIN_BPM) / low.max(TEMPO_MIN_BPM) > MAX_TEMPO_RATIO
            }
            Self::Level { law, max_gain } => {
                let leaves_range =
                    law.gain(low) < max_gain && law.gain(high) > max_gain * (1.0 + 1e-9);
                leaves_range || high - low > MAX_FADER_TRAVEL
            }
        }
    }

    /// Emit the segment `from -> to` without its end point.
    fn push_segment(
        self,
        from: &OutputPoint,
        to: &OutputPoint,
        base: Beat,
        points: &mut Vec<AutomationPoint>,
    ) -> Result<(), OxitoneError> {
        let Some([out, r#in]) = segment_handles(from.mode) else {
            points.push(self.held_point(base.checked_add(from.beat)?, from.value));
            return Ok(());
        };
        let output = |progress: f64| from.value + (to.value - from.value) * progress;
        let whole = Piece {
            x: [0.0, out[0], r#in[0], 1.0],
            y: [from.value, output(out[1]), output(r#in[1]), to.value],
        };
        let (start, end) = (from.beat.to_f64(), to.beat.to_f64());
        let mut pending = vec![(whole, 0)];
        while let Some((piece, splits)) = pending.pop() {
            if splits < MAX_SPLITS && self.needs_split(piece.y[0], piece.y[3]) {
                let [first, second] = piece.halves();
                pending.push((second, splits + 1));
                pending.push((first, splits + 1));
                continue;
            }
            let beat = if piece.x[0] == 0.0 {
                from.beat
            } else {
                Beat::from_f64(start + (end - start) * piece.x[0])?
            };
            points.push(AutomationPoint {
                beat: base.checked_add(beat)?,
                value: self.lane_value(piece.y[0]),
                curve: Some(self.piece_curve(&piece)),
            });
        }
        Ok(())
    }

    /// The piece over lane values, with the same slope at both ends.
    fn piece_curve(self, piece: &Piece) -> Curve {
        let [start, out, r#in, end] = piece.y;
        let flat = start == end && out == start && r#in == end;
        let (from, to) = (self.lane_value(start), self.lane_value(end));
        // A piece beyond the lane's range sits on its edge.
        if flat || (from == to && (from == 0.0 || from == 1.0)) {
            return Curve::Linear {};
        }
        let [x0, x1, x2, x3] = piece.x;
        let time = |x: f64| ((x - x0) / (x3 - x0)).clamp(0.0, 1.0);
        Curve::Bezier {
            out: [time(x1), self.handle_value(start, out)],
            r#in: [time(x2), self.handle_value(end, r#in)],
        }
    }
}

/// A cubic Bezier over `x` (fraction of the whole segment) and imported output.
#[derive(Clone, Copy)]
struct Piece {
    x: [f64; 4],
    y: [f64; 4],
}

impl Piece {
    fn halves(self) -> [Piece; 2] {
        let (x, y) = (halve(self.x), halve(self.y));
        [0, 1].map(|half| Piece {
            x: x[half],
            y: y[half],
        })
    }
}

/// De Casteljau subdivision at the midpoint.
fn halve([a, b, c, d]: [f64; 4]) -> [[f64; 4]; 2] {
    let mid = |p: f64, q: f64| 0.5 * (p + q);
    let (ab, bc, cd) = (mid(a, b), mid(b, c), mid(c, d));
    let (abc, bcd) = (mid(ab, bc), mid(bc, cd));
    let centre = mid(abc, bcd);
    [[a, ab, abc, centre], [centre, bcd, cd, d]]
}
