//! Edge and quantization transition detection helpers for compiled automation.

use super::chance::EvalContext;
use super::eval::Node;

/// Period starts and pulse edges of a gate/square inside `[start, end)`.
pub(super) fn push_periodic_edges(
    out: &mut Vec<f64>,
    start: f64,
    end: f64,
    period: f64,
    phase: f64,
    width: f64,
) {
    let first = ((start - phase) / period).ceil() as i64;
    let last = ((end - phase) / period).ceil() as i64;
    for k in first..=last {
        for edge in [
            phase + k as f64 * period,
            phase + (k as f64 + width) * period,
        ] {
            if edge >= start && edge < end {
                out.push(edge);
            }
        }
    }
}

/// Period wrap points of a saw/ramp wave inside `[start, end)`.
pub(super) fn push_period_starts(
    out: &mut Vec<f64>,
    start: f64,
    end: f64,
    period: f64,
    phase: f64,
) {
    let first = ((start - phase) / period).ceil() as i64;
    let last = ((end - phase) / period).ceil() as i64;
    for k in first..=last {
        let edge = phase + k as f64 * period;
        if edge >= start && edge < end {
            out.push(edge);
        }
    }
}

/// Staircase threshold transitions for `UnaryOp::Quantize` inside `[start, end)`.
pub(super) fn push_quantize_edges(
    nodes: &[Node],
    input: usize,
    steps: u32,
    start: f64,
    end: f64,
    ctx: &EvalContext,
    out: &mut Vec<f64>,
) {
    let grid = super::TEMPO_BAKE_GRID_BEAT;
    if end <= start || ((end - start) / grid) > super::TEMPO_BAKE_MAX_SEGMENTS as f64 {
        return;
    }
    let levels = f64::from(steps) - 1.0;
    let q = |t: f64| (nodes[input].value_at(nodes, t, ctx) * levels).round() as i64;
    let mut t0 = start;
    let mut q0 = q(t0);
    while t0 < end {
        let t1 = (t0 + grid).min(end);
        let q1 = q(t1);
        if q0 != q1 && !nodes[input].has_edge(nodes, t0, t1, ctx) {
            let (mut lo, mut hi) = (t0, t1);
            for _ in 0..16 {
                let mid = 0.5 * (lo + hi);
                if q(mid) != q0 {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            if hi >= start && hi < end {
                out.push(hi);
            }
        }
        t0 = t1;
        q0 = q1;
    }
}
