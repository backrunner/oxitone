//! Shade the difference to unity. The two parts of the gain step have independent time rulers.
use crate::{
    app::preview::alpha,
    plugin::plot::{dispatch::Plot, visuals::trace},
    ui::theme::Theme,
};
use gpui::*;

pub(super) fn transfer(plot: &Plot, knee: f32, at: Bounds<Pixels>, t: Theme, w: &mut Window) {
    let ([_, output], [handle]) = (plot.traces.as_slice(), plot.handles.as_slice()) else {
        return;
    };
    let tint = t.track(0);
    let at_xy = |x, y| at.origin + point(at.size.width * x, at.size.height * y);
    let (threshold, level) = handle.position;
    // Shaded transition and the threshold reference. They are distinct from the unity diagonal.
    if knee > 0. {
        let start = threshold - knee * 0.5;
        let band = Bounds::new(at_xy(start, 0.), size(at.size.width * knee, at.size.height));
        w.paint_quad(fill(band, alpha(tint, 0.09)));
        for x in [start, start + knee] {
            w.paint_quad(fill(
                Bounds::new(at_xy(x, 0.), size(px(1.), at.size.height)),
                alpha(tint, 0.29),
            ));
        }
    }
    for i in 1..28 {
        let center = at_xy(i as f32 / 28., 1.);
        let height = if i % 4 == 0 { 6. } else { 3. };
        w.paint_quad(fill(
            Bounds::new(center - point(px(0.), px(height)), size(px(1.), px(height))),
            alpha(t.muted, 0.7),
        ));
        let left = at_xy(0., 1. - i as f32 / 28.);
        w.paint_quad(fill(
            Bounds::new(left, size(px(height), px(1.))),
            alpha(t.muted, 0.7),
        ));
    }
    w.paint_quad(fill(
        Bounds::new(at_xy(threshold, 0.), size(px(1.), at.size.height)),
        alpha(tint, 0.65),
    ));
    w.paint_quad(fill(
        Bounds::new(at_xy(0., level), size(at.size.width * threshold, px(1.))),
        alpha(tint, 0.55),
    ));
    // Split at unity to keep upward makeup and downward compression distinguishable.
    for (below, color) in [(false, t.secondary), (true, tint)] {
        let mut path = PathBuilder::fill();
        path.move_to(at_xy(0., 1.));
        for &(x, y) in &output.points {
            path.line_to(at_xy(x, if below { y.max(1. - x) } else { y.min(1. - x) }));
        }
        path.line_to(at_xy(1., 0.));
        path.close();
        if let Ok(shape) = path.build() {
            w.paint_path(shape, alpha(color, 0.23));
        }
    }
    for i in 0..36 {
        let x = i as f32 / 36.;
        let end = x + 0.016;
        trace(
            at,
            [(x, 1. - x), (end, 1. - end)].into_iter(),
            alpha(t.muted, 0.82).into(),
            1.15,
            w,
        );
    }
    crate::plugin::plot::visuals::beam(at, output.points.iter().copied(), tint, 2.1, w);
}

pub(super) fn step(plot: &Plot, at: Bounds<Pixels>, t: Theme, w: &mut Window, cx: &mut App) {
    let tint = t.track(0);
    for (u, name) in [(0.25, "Attack"), (0.75, "Release")] {
        super::labels::text(
            name,
            at.origin + point(at.size.width * u, px(-17.)),
            t.muted,
            Some(at),
            w,
            cx,
        );
    }
    w.paint_quad(fill(
        Bounds::new(
            at.origin + point(at.size.width * 0.5, px(0.)),
            size(px(1.), at.size.height),
        ),
        alpha(t.muted, 0.72),
    ));
    for handle in &plot.handles {
        let (x, y) = handle.position;
        let start = at.origin + point(at.size.width * x, at.size.height * y);
        w.paint_quad(fill(
            Bounds::new(start, size(px(1.), at.size.height * (1. - y))),
            alpha(tint, 0.6),
        ));
    }
}
