//! Automation envelopes: point order, output range and segment shapes.

use oxitone_core::wire::{AutomationPoint, AutomationSourceSpec, Curve, CurveKind};
use oxitone_core::{Beat, OxitoneError};

use crate::ir::{ImportedAutomationLane, ImportedCurveMode};

/// Width of a vertical jump. Oxitone curves need strictly increasing beats, so the value before a
/// jump is held until just short of it.
const JUMP_BEATS: f64 = 1.0 / 1024.0;

/// A lane point in output units (see [`ImportedAutomationLane`]).
#[derive(Debug, Clone, Copy)]
pub(super) struct OutputPoint {
    pub beat: Beat,
    pub value: f64,
    pub mode: ImportedCurveMode,
}

/// Lane points at strictly increasing beats, scaled to the lane's output range.
pub(super) fn output_points(
    lane: &ImportedAutomationLane,
) -> Result<Vec<OutputPoint>, OxitoneError> {
    let mut out: Vec<OutputPoint> = Vec::with_capacity(lane.points.len());
    for point in &lane.points {
        let next = OutputPoint {
            beat: point.beat,
            value: lane.min_value + point.value.clamp(0.0, 1.0) * (lane.max_value - lane.min_value),
            mode: point.mode,
        };
        let beat = next.beat.to_f64();
        let Some(last) = out.last().copied() else {
            out.push(next);
            continue;
        };
        if beat < last.beat.to_f64() {
            continue;
        }
        if beat == last.beat.to_f64() {
            out.pop();
            let held = beat - JUMP_BEATS;
            if out.last().is_some_and(|before| before.beat.to_f64() < held) {
                out.push(OutputPoint {
                    beat: Beat::from_f64(held)?,
                    value: last.value,
                    mode: ImportedCurveMode::Step,
                });
            }
        }
        out.push(next);
    }
    Ok(out)
}

/// Lane source for targets that follow the 0..1 output directly.
pub(super) fn curve_source(points: &[OutputPoint]) -> AutomationSourceSpec {
    let curve = |index: usize| {
        let from = points[index];
        let to = points.get(index + 1).unwrap_or(&from);
        match from.mode {
            ImportedCurveMode::Step => Curve::Step {},
            ImportedCurveMode::Linear => Curve::Linear {},
            ImportedCurveMode::Smooth => Curve::Smooth {},
            ImportedCurveMode::Tension(tension) => {
                let [out, r#in] = tension_handles(tension);
                let value = |progress: f64| from.value + (to.value - from.value) * progress;
                Curve::Bezier {
                    out: [out[0], value(out[1])],
                    r#in: [r#in[0], value(r#in[1])],
                }
            }
        }
    };
    source_from_points(
        points
            .iter()
            .enumerate()
            .map(|(index, point)| AutomationPoint {
                beat: point.beat,
                value: point.value,
                curve: Some(curve(index)),
            })
            .collect(),
    )
}

pub(super) fn source_from_points(points: Vec<AutomationPoint>) -> AutomationSourceSpec {
    match points.as_slice() {
        [] => AutomationSourceSpec::Constant { value: 0.5 },
        [only] => AutomationSourceSpec::Constant { value: only.value },
        _ => AutomationSourceSpec::Curve {
            interpolation: CurveKind::Linear,
            points,
        },
    }
}

/// Cubic Bezier handles of a segment as `[beat fraction, value fraction]`; `None` holds.
pub(super) fn segment_handles(mode: ImportedCurveMode) -> Option<[[f64; 2]; 2]> {
    const THIRD: f64 = 1.0 / 3.0;
    match mode {
        ImportedCurveMode::Step => None,
        ImportedCurveMode::Linear => Some([[THIRD, THIRD], [2.0 * THIRD, 2.0 * THIRD]]),
        ImportedCurveMode::Smooth => Some([[THIRD, 0.0], [2.0 * THIRD, 1.0]]),
        ImportedCurveMode::Tension(tension) => Some(tension_handles(tension)),
    }
}

/// Approximate an FL single curve (`-1.0..=1.0`): positive tension rises early, negative late.
fn tension_handles(tension: f64) -> [[f64; 2]; 2] {
    let bend = 0.30 * tension.clamp(-0.95, 0.95);
    [[0.33 - bend, 0.33 + bend], [0.67 - bend, 0.67 + bend]]
}
