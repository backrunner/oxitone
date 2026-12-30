//! The mixer and the plugin dials share a 270° scale. Draw both edges of
//! the band directly, without stroking a polyline at every pointer position.
use gpui::{point, px, Path, PathBuilder, Pixels, Point};
use std::f32::consts::TAU;

pub(crate) fn sweep(fraction: f32) -> f32 {
    TAU * (-0.625 + 0.75 * fraction)
}

fn polar(center: Point<Pixels>, angle: f32, radius: f32) -> Point<Pixels> {
    let (sin, cos) = angle.sin_cos();
    center + point(px(radius * cos), px(radius * sin))
}

/// Quadratic arcs meet at their common tangent. With at most 30° per segment
/// the radial error stays below 0.025 pt even on the largest (up to 41 pt) scale.
fn edge(
    center: Point<Pixels>,
    radius: f32,
    from: f32,
    to: f32,
    segments: usize,
) -> impl Iterator<Item = (Point<Pixels>, Point<Pixels>)> {
    let step = (to - from) / segments as f32;
    let control = radius / (step * 0.5).cos();
    (1..=segments).map(move |i| {
        let end = from + step * i as f32;
        (
            polar(center, end, radius),
            polar(center, end - step * 0.5, control),
        )
    })
}

pub(crate) fn band(
    center: Point<Pixels>,
    radius: f32,
    width: f32,
    from: f32,
    to: f32,
) -> Option<Path> {
    let span = (to - from).abs();
    if span == 0. || span > 1. || !span.is_finite() {
        return None;
    }
    let (inner, outer) = (radius - width * 0.5, radius + width * 0.5);
    let segments = (span * 9.).ceil() as usize;
    let (start, end) = (sweep(from), sweep(to));
    let mut path = PathBuilder::fill();
    path.move_to(polar(center, start, outer));
    for (tip, control) in edge(center, outer, start, end, segments) {
        path.curve_to(tip, control);
    }
    path.line_to(polar(center, end, inner));
    for (tip, control) in edge(center, inner, end, start, segments) {
        path.curve_to(tip, control);
    }
    path.close();
    path.build().ok()
}

#[cfg(test)]
#[path = "../../tests/unit/ui/dial_track.rs"]
mod tests;
