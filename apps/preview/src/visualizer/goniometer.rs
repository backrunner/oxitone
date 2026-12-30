//! Centered stereo Lissajous and unrotated L/R axes.
use crate::{
    app::preview::alpha,
    plugin::plot::{graph::labels::text, visuals::trace},
    ui::theme::Theme,
};
use gpui::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    Lissajous,
    Xy,
}

impl Mode {
    /// Screen axes run right and down. Positive Side (L − R) points left so
    /// positive left-only and right-only inputs land on the labelled diagonals.
    pub(super) fn project(self, [l, r]: [f32; 2], gain: f32) -> (f32, f32) {
        let (l, r) = (f64::from(l), f64::from(r));
        let gain = f64::from(gain);
        let (x, y) = match self {
            Self::Xy => ((l * gain).clamp(-1., 1.), (r * gain).clamp(-1., 1.)),
            Self::Lissajous => {
                // The rotated full-scale square is |Mid| + |Side| <= 1.
                // Reduce both channels together when zoom exceeds that boundary.
                let scale = gain * 0.5 / (l.abs().max(r.abs()) * gain).max(1.);
                ((r - l) * scale, (l + r) * scale)
            }
        };
        ((1. + x as f32) * 0.5, (1. - y as f32) * 0.5)
    }

    fn labels(self) -> [&'static str; 4] {
        match self {
            Self::Xy => ["L+", "R+", "L−", "R−"],
            Self::Lissajous => ["−S", "+M", "+S", "−M"],
        }
    }
}

pub(super) fn guides(
    at: Bounds<Pixels>,
    bounds: Bounds<Pixels>,
    mode: Mode,
    t: Theme,
    window: &mut Window,
    cx: &mut App,
) {
    let color = |a| alpha(t.muted, a).into();
    if mode == Mode::Xy {
        for axis in [[(0., 0.5), (1., 0.5)], [(0.5, 0.), (0.5, 1.)]] {
            trace(at, axis.into_iter(), color(0.38), 1., window);
        }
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
        let diamond = [(0.5, 0.), (1., 0.5), (0.5, 1.), (0., 0.5), (0.5, 0.)];
        trace(at, diamond.into_iter(), color(0.40), 1., window);
        // Only draw L/R diagonals. A vertical or horizontal trace must always
        // come from a mono or opposite-polarity input.
        for axis in [[(0.25, 0.25), (0.75, 0.75)], [(0.75, 0.25), (0.25, 0.75)]] {
            trace(at, axis.into_iter(), color(0.25), 1., window);
        }
    }
    let labels = mode.labels();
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
    if mode == Mode::Lissajous {
        let d = r * 0.5 + px(9.);
        label("+L", -d, -d);
        label("+R", d, -d);
        label("−R", -d, d);
        label("−L", d, d);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/visualizer/goniometer.rs"]
mod tests;
