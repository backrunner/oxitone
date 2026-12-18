//! Head-on view of the two modulation controls with a shared tape path.
//! Rotating spokes are separate from the stationary scales and value markers.
use crate::{
    app::preview::alpha,
    ui::theme::{mix, Theme},
};
use gpui::*;
use std::f32::consts::TAU;

type P = Point<Pixels>;

fn disc(w: &mut Window, point: P, r: f32, color: impl Into<Background>) {
    let d = px(r);
    w.paint_quad(
        fill(
            Bounds::new(point - gpui::point(d, d), size(d * 2., d * 2.)),
            color,
        )
        .corner_radii(d),
    );
}

fn steel(t: Theme) -> Background {
    let (hi, lo) = if t.dark {
        (0xe0dcd4, 0x55555a)
    } else {
        (0xffffff, 0x818995)
    };
    linear_gradient(
        150.,
        linear_color_stop(rgb(hi), 0.),
        linear_color_stop(rgb(lo), 1.),
    )
}

fn axle(w: &mut Window, p: P, r: f32, t: Theme) {
    disc(w, p, r, rgb(0x141517));
    disc(w, p, r * 0.78, steel(t));
    disc(w, p, r * 0.55, rgb(0x42454a));
    disc(w, p, r * 0.31, steel(t));
}

fn hub(w: &mut Window, c: P, r: f32, amount: f32, phase: f32, color: u32, t: Theme) {
    let polar = |angle: f32, d: f32| c + point(px(r * d * angle.cos()), px(r * d * angle.sin()));
    let turn = TAU * 0.80 * amount;
    disc(
        w,
        c + point(px(0.), px(2.)),
        r * 0.92,
        alpha(0x000000, t.shadow),
    );
    disc(w, c, r * 0.91, steel(t));
    disc(w, c, r * 0.87, rgb(0x231814));
    // Concentric windings are visible only through the three open sectors.
    for i in 0..15 {
        let radius = 0.83 - i as f32 * 0.037;
        disc(
            w,
            c,
            r * radius,
            rgb(if i % 2 == 0 { 0x523329 } else { 0x42271e }),
        );
    }
    for i in 0..3 {
        let angle = phase + TAU * (i as f32 / 3. + 0.10);
        let mut spoke = PathBuilder::fill();
        spoke.move_to(polar(angle - 0.32, 0.30));
        spoke.line_to(polar(angle - 0.18, 0.91));
        spoke.line_to(polar(angle + 0.18, 0.91));
        spoke.line_to(polar(angle + 0.32, 0.30));
        spoke.close();
        if let Ok(p) = spoke.build() {
            w.paint_path(p, steel(t));
        }
        disc(w, polar(angle, 0.54), r * 0.058, rgb(0x383639));
        disc(w, polar(angle, 0.54), r * 0.032, rgb(0x1f2124));
    }
    w.paint_quad(quad(
        Bounds::new(
            c - point(px(r * 0.89), px(r * 0.89)),
            size(px(r * 1.78), px(r * 1.78)),
        ),
        px(r),
        alpha(0, 0.),
        px(r * 0.11),
        rgb(if t.dark { 0x9c9c9f } else { 0xc3c9ce }),
        BorderStyle::default(),
    ));
    disc(w, c, r * 0.365, steel(t));
    axle(w, c, r * 0.25, t);
    let start = TAU * 0.35;
    // Engraved scale from lower left to lower right.
    let mut ticks = PathBuilder::stroke(px(1.1));
    for i in 0..=40 {
        let a = start + TAU * 0.8 * i as f32 / 40.;
        ticks.move_to(polar(a, 0.98));
        ticks.line_to(polar(a, if i % 5 == 0 { 1.07 } else { 1.02 }));
    }
    if let Ok(path) = ticks.build() {
        w.paint_path(path, alpha(t.muted, 0.72));
    }
    if amount > 0. {
        let mut sweep = PathBuilder::stroke(px(2.5));
        sweep.move_to(polar(start, 0.97));
        for i in 1..=64 {
            sweep.line_to(polar(start + turn * i as f32 / 64., 0.97));
        }
        if let Ok(path) = sweep.build() {
            w.paint_path(path, rgb(color));
        }
    }
    disc(w, polar(start + turn, 0.97), 3.2, rgb(color));
}

pub(super) fn paint(
    at: Bounds<Pixels>,
    wow: f32,
    flutter: f32,
    phase: f32,
    t: Theme,
    w: &mut Window,
) {
    let width = f32::from(at.size.width);
    let height = f32::from(at.size.height);
    let r = (0.21 * width).min(height / 2.75).max(1.);
    let center = at.center() - point(px(0.), px(0.24 * r));
    let span = (width * 0.25).min(1.72 * r);
    let left = center - point(px(span), px(0.));
    let right = center + point(px(span), px(0.));
    let roller = |side: f32| center + point(px(side * (span + 0.48 * r)), px(1.23 * r));
    let arm = |side: f32| center + point(px(side * 0.74 * r), px(1.15 * r));
    for c in [roller(-1.), roller(1.), arm(-1.), arm(1.)] {
        axle(w, c, r * 0.14, t);
    }
    for n in [-1., 0., 1.] {
        let p = center + point(px((n * 0.37 - 0.14) * r), px(1.07 * r));
        let b = Bounds::new(p, size(px(0.28 * r), px(0.18 * r)));
        w.paint_quad(fill(b, steel(t)).corner_radii(px(2.)));
        w.paint_quad(fill(
            Bounds::new(
                p + point(px(0.11 * r), px(0.)),
                size(px(0.05 * r), px(0.18 * r)),
            ),
            rgb(0x393738),
        ));
    }
    let mut tape = PathBuilder::stroke(px(2.));
    let down = point(px(0.), px(r * 0.14));
    let side = point(px(r * 0.14), px(0.));
    tape.move_to(left - point(px(0.79 * r), px(0.)));
    tape.line_to(roller(-1.) - side);
    tape.line_to(roller(-1.) + down);
    tape.line_to(arm(-1.) + down);
    tape.line_to(arm(1.) + down);
    tape.line_to(roller(1.) + down);
    tape.line_to(roller(1.) + side);
    tape.line_to(right + point(px(0.79 * r), px(0.)));
    if let Ok(path) = tape.build() {
        w.paint_path(path, rgb(mix(t.accent, 0x542e1e, 0.45)));
    }
    hub(w, left, r, wow, phase, t.accent, t);
    hub(w, right, r, flutter, phase + TAU / 12., t.secondary, t);
}
