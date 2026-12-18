//! Polar M/S and Lissajous L/R use distinct axes and clipping geometry.
use crate::{
    app::preview::alpha,
    plugin::plot::{graph::labels::text, visuals::trace},
    ui::theme::Theme,
};
use gpui::*;
use std::f32::consts::TAU;

/// R is on the right. Only the radius saturates at the edge of the polar scope.
pub(super) fn project([l, r]: [f32; 2], gain: f32, xy: bool) -> (f32, f32) {
    if xy {
        return (
            (1. + (l * gain).clamp(-1., 1.)) * 0.5,
            (1. - (r * gain).clamp(-1., 1.)) * 0.5,
        );
    }
    let x = (r - l) * gain * 0.5;
    let y = (l + r) * gain * 0.5;
    let span = (x * x + y * y).sqrt().max(1.);
    ((1. + x / span) * 0.5, (1. - y / span) * 0.5)
}

fn radial(angle: f32, radius: f32) -> (f32, f32) {
    (
        0.5 + 0.5 * radius * angle.cos(),
        0.5 + 0.5 * radius * angle.sin(),
    )
}

pub(super) fn guides(
    at: Bounds<Pixels>,
    bounds: Bounds<Pixels>,
    xy: bool,
    t: Theme,
    window: &mut Window,
    cx: &mut App,
) {
    let color = |a| alpha(t.muted, a).into();
    let pairs = [[(0., 0.5), (1., 0.5)], [(0.5, 0.), (0.5, 1.)]];
    for axis in pairs {
        trace(at, axis.into_iter(), color(0.38), 1., window);
    }
    if xy {
        for q in [0., 0.25, 0.75, 1.] {
            trace(at, [(q, 0.), (q, 1.)].into_iter(), color(0.18), 1., window);
            trace(at, [(0., q), (1., q)].into_iter(), color(0.18), 1., window);
        }
        trace(
            at,
            [(0., 1.), (1., 0.)].into_iter(),
            color(0.28),
            1.,
            window,
        );
        trace(
            at,
            [(0., 0.), (1., 1.)].into_iter(),
            color(0.18),
            1.,
            window,
        );
    } else {
        for radius in [0.25, 0.5, 0.75, 1.] {
            trace(
                at,
                (0..=128).map(|i| radial(i as f32 * TAU / 128., radius)),
                color(if radius == 1. { 0.32 } else { 0.17 }),
                1.,
                window,
            );
        }
        for i in 0..72 {
            let angle = i as f32 * TAU / 72.;
            let (from, opacity) = if i % 9 == 0 {
                (0., 0.36)
            } else if i % 3 == 0 {
                (0.94, 0.45)
            } else {
                (0.975, 0.32)
            };
            trace(
                at,
                [radial(angle, from), radial(angle, 1.)].into_iter(),
                color(opacity),
                1.,
                window,
            );
        }
    }
    let labels = if xy {
        ["L+", "R+", "L−", "R−"]
    } else {
        ["+S", "M", "−S", "−M"]
    };
    let origin = at.center();
    let r = at.size.width * 0.5;
    let mut label = |caption: &str, dx, dy| {
        text(
            caption,
            origin + point(dx, dy - px(6.)),
            t.muted,
            Some(bounds),
            window,
            cx,
        )
    };
    for (caption, dx, dy) in [
        (labels[0], r + px(12.), px(0.)),
        (labels[1], px(0.), -r - px(10.)),
        (labels[2], -r - px(12.), px(0.)),
        (labels[3], px(0.), r + px(10.)),
    ] {
        label(caption, dx, dy);
    }
    if !xy {
        let d = r * std::f32::consts::FRAC_1_SQRT_2 + px(8.);
        label("L", -d, -d);
        label("R", d, -d);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/visualizer/goniometer.rs"]
mod tests;
