//! Emitted light: soft pools behind panels and luminous strokes on displays.
use crate::{app::preview::alpha, ui::theme::mix};
use gpui::*;

/// A round pool of light with no hard core.
pub(crate) fn pool(center: Point<Pixels>, radius: f32, color: u32, strength: f32, w: &mut Window) {
    let core = radius * 0.35;
    w.paint_drop_shadows(
        Bounds::new(
            center - point(px(core), px(core)),
            size(px(core * 2.), px(core * 2.)),
        ),
        Corners::all(px(core)),
        &[BoxShadow {
            color: alpha(color, strength).into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(radius * 0.5),
            spread_radius: px(0.),
            inset: false,
        }],
    );
}

fn stroke(points: &[Point<Pixels>], width: f32, color: impl Into<Background>, w: &mut Window) {
    let mut path = PathBuilder::stroke(px(width));
    for (i, p) in points.iter().enumerate() {
        if i == 0 {
            path.move_to(*p);
        } else {
            path.line_to(*p);
        }
    }
    if let Ok(path) = path.build() {
        w.paint_path(path, color);
    }
}

/// A narrow light spill keeps neighboring curves distinguishable at crossings.
pub(crate) fn beam(points: &[Point<Pixels>], color: u32, width: f32, w: &mut Window) {
    if points.len() < 2 {
        return;
    }
    stroke(points, width * 2.8, alpha(color, 0.11), w);
    stroke(points, width, rgb(mix(color, 0xffffff, 0.13)), w);
}

/// A lamp or tracking dot.
pub(crate) fn dot(center: Point<Pixels>, radius: f32, color: u32, w: &mut Window) {
    pool(center, radius * 5., color, 0.55, w);
    let mut disc = |r: f32, fillcolor: Rgba| {
        w.paint_quad(
            fill(
                Bounds::new(center - point(px(r), px(r)), size(px(r * 2.), px(r * 2.))),
                fillcolor,
            )
            .corner_radii(px(r)),
        );
    };
    disc(radius, rgb(color));
    disc(radius * 0.55, rgb(mix(color, 0xffffff, 0.78)));
}
