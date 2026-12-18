//! Small, bounded drawing routines for the source charts.
use crate::{
    app::preview::alpha,
    plugin::plot::dispatch::{Diagram, Plot},
    ui::theme::{mix, Theme},
};
use gpui::*;

pub(super) fn backdrop(plot: &Plot, at: Bounds<Pixels>, t: Theme, w: &mut Window) {
    if let Some(max) = plot.frequency_limit {
        let scale = (max / 20.).ln();
        if scale > 0. {
            for base in [10., 100., 1000., 10000.] {
                for multiplier in 2..10 {
                    let hz = base * multiplier as f32;
                    if hz <= 20. || hz >= max {
                        continue;
                    }
                    let x = (hz / 20.).ln() / scale;
                    let start = at.origin + point(at.size.width * x, px(0.));
                    w.paint_quad(fill(
                        Bounds::new(start, size(px(1.), at.size.height)),
                        alpha(t.faint, 0.12),
                    ));
                }
            }
        }
    }
    match plot.diagram {
        Diagram::Equalizer => {
            for handle in &plot.handles {
                let color = t.track(handle.color);
                let (x, y) = handle.position;
                // A vertical reference connects each handle to the frequency scale.
                let start = at.origin + point(at.size.width * x, at.size.height * y);
                w.paint_quad(fill(
                    Bounds::new(start, size(px(1.), at.size.height * (1. - y))),
                    alpha(color, 0.5),
                ));
                w.paint_quad(
                    fill(
                        Bounds::new(
                            point(start.x - px(6.), at.bottom() - px(3.)),
                            size(px(12.), px(3.)),
                        ),
                        rgb(color),
                    )
                    .corner_radii(px(1.5)),
                );
            }
            let start = at.origin + point(px(0.), at.size.height * plot.baseline);
            w.paint_quad(fill(
                Bounds::new(start, size(at.size.width, px(1.))),
                alpha(t.muted, 0.55),
            ));
        }
        Diagram::Room { width } => room(plot, at, width, t, w),
        Diagram::Echoes => super::echoes::paint(plot, at, t, w),
        _ => {}
    }
}

/// Reference units on the mid and side axes must be the same size.
pub(super) fn field(bounds: Bounds<Pixels>, t: Theme, w: &mut Window) -> Bounds<Pixels> {
    let center = bounds.center();
    let side = bounds.size.width.min(bounds.size.height);
    let at = Bounds::new(center - point(side / 2., side / 2.), size(side, side));
    let mut spokes = PathBuilder::stroke(px(1.));
    for i in 0..16 {
        let angle = std::f32::consts::PI * i as f32 / 16.;
        let v = point(side * angle.sin() * 0.50, side * angle.cos() * 0.50);
        spokes.move_to(center - v);
        spokes.line_to(center + v);
    }
    if let Ok(path) = spokes.build() {
        w.paint_path(path, alpha(t.faint, 0.24));
    }
    for i in 1..=5 {
        let r = side * i as f32 / 10.;
        w.paint_quad(quad(
            Bounds::new(center - point(r, r), size(r * 2., r * 2.)),
            r,
            alpha(t.accent, 0.016),
            px(1.),
            alpha(t.faint, 0.32),
            BorderStyle::default(),
        ));
    }
    at
}

fn room(plot: &Plot, at: Bounds<Pixels>, width: f32, t: Theme, w: &mut Window) {
    let Some(handle) = plot.handles.first() else {
        return;
    };
    let (x, y) = handle.position;
    let vanishing = at.origin + point(at.size.width * x, at.size.height * y);
    let project = |u: f32, v: f32, d: f32| {
        let point = at.origin + point(at.size.width * u, at.size.height * v);
        vanishing + (point - vanishing) * d
    };
    // The node controls the vanishing point. The room's aperture represents
    // stereo width. These are control coordinates, not an acoustic simulation.
    let half = 0.28 + 0.13 * width.clamp(0., 2.);
    let left = 0.5 - half;
    let right = 0.5 + half;
    let mut guides = PathBuilder::stroke(px(0.85));
    for i in 0..=10 {
        let u = i as f32 / 10.;
        for (x, y) in [
            (left + (right - left) * u, 0.),
            (left + (right - left) * u, 1.),
            (left, u),
            (right, u),
        ] {
            guides.move_to(project(x, y, 0.04));
            guides.line_to(project(x, y, 1.));
        }
    }
    if let Ok(path) = guides.build() {
        w.paint_path(path, alpha(t.accent, 0.25));
    }
    for i in (1..=22).rev() {
        let z = i as f32 / 22.;
        let d = z.powf(1.65);
        let bounds = Bounds::from_corners(project(left, 0., d), project(right, 1., d));
        let color = mix(t.accent, t.track(3), z);
        w.paint_quad(quad(
            bounds,
            px(1. + z * 9.),
            alpha(color, 0.015),
            px(if i % 4 == 2 { 1.5 } else { 1. }),
            alpha(color, 0.78 - 0.51 * z),
            BorderStyle::default(),
        ));
    }
    for r in [22., 14.] {
        w.paint_quad(
            fill(
                Bounds::new(
                    vanishing - point(px(r), px(r)),
                    size(px(2. * r), px(2. * r)),
                ),
                alpha(t.accent, 0.16),
            )
            .corner_radii(px(r)),
        );
    }
}

pub(super) fn region(kind: Diagram, at: Bounds<Pixels>, color: u32, w: &mut Window) {
    let harmonic = kind == Diagram::Harmonics;
    let pad = kind == Diagram::Pads;
    let gradient = linear_gradient(
        180.,
        linear_color_stop(alpha(color, if harmonic { 0.85 } else { 0.28 }), 0.),
        linear_color_stop(alpha(color, 0.08), 1.),
    );
    let radius = if harmonic { 1.5 } else { 0. };
    w.paint_quad(quad(
        at,
        px(radius),
        gradient,
        px(1.),
        alpha(color, 0.66),
        BorderStyle::default(),
    ));
    if harmonic || pad {
        let h = if pad { 4. } else { 2. };
        w.paint_quad(
            fill(
                Bounds::new(at.origin, size(at.size.width, px(h).min(at.size.height))),
                rgb(color),
            )
            .corner_radii(px(h * 0.5)),
        );
    }
}
