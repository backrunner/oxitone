//! Front elevation of a two-track deck. Light and stationary graduations stay
//! in place. Both wheels share a single cached alpha mask, rotated by Metal.
use crate::{app::preview::alpha, ui::theme::Theme};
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
        (0xecf0ef, 0x737d88)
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

fn ports(w: &mut Window, cx: &App, center: P, r: f32, phase: f32) {
    // Quantize mask resolution, not geometry. A resize reuses the same small
    // set of masks. The transform rotates about the exact spindle center.
    let half = ((r / 24.).ceil() * 24.).clamp(48., 192.);
    let side = px(half * 2.);
    let scale = w.scale_factor();
    let origin =
        (center - point(px(half), px(half))).map(|v| px((f32::from(v) * scale).round() / scale));
    let bounds = Bounds::new(origin, size(side, side));
    let ports: &[u8] = include_bytes!("reel.svg");
    for (dy, ink, key, data) in [
        (1.2, alpha(0xffffff, 0.63), "oxitone-tape-reel", ports),
        (0., alpha(0x161416, 1.), "oxitone-tape-reel", ports),
        (
            0.,
            alpha(0x986346, 0.82),
            "oxitone-tape-winding",
            include_bytes!("winding.svg"),
        ),
    ] {
        let pose = TransformationMatrix::unit()
            .translate((center + point(px(0.), px(dy))).scale(scale))
            .rotate(radians(phase))
            .scale(size(r / half, r / half))
            .translate(bounds.center().scale(-scale));
        let _ = w.paint_svg(bounds, key.into(), Some(data), pose, ink.into(), cx);
    }
}

fn hub(w: &mut Window, cx: &App, c: P, r: f32, amount: f32, phase: f32, color: u32, t: Theme) {
    let polar = |angle: f32, d: f32| c + point(px(r * d * angle.cos()), px(r * d * angle.sin()));
    let down = point(px(0.), px((r * 0.042).min(5.)));
    disc(w, c + down, r * 0.955, alpha(0, 0.62));
    disc(w, c, r * 0.96, rgb(0x060609));
    disc(w, c, r * 0.92, steel(t));
    disc(w, c, r * 0.90, rgb(0x626870));
    disc(
        w,
        c,
        r * 0.887,
        linear_gradient(
            32.,
            linear_color_stop(rgb(0x9da5ab), 0.),
            linear_color_stop(rgb(0xf0efe8), 1.),
        ),
    );
    ports(w, cx, c, r * 0.92, phase);
    // The hub has a fixed light source and a moving, keyed locking ring.
    disc(w, c, r * 0.308, rgb(0x596069));
    disc(w, c, r * 0.292, steel(t));
    disc(w, c, r * 0.272, rgb(0x1a1c20));
    disc(w, c, r * 0.238, rgb(0x333940));
    for i in 0..3 {
        let edge = phase + TAU * i as f32 / 3.;
        disc(w, polar(edge, 0.204), r * 0.038, rgb(0x101115));
    }
    disc(w, polar(phase, 0.204), r * 0.027, rgb(color));
    axle(w, c, r * 0.147, t);
    // The outer scales stay fixed while the metal turns.
    let start = TAU * 0.35;
    let turn = TAU * 0.80 * amount;
    let mut ticks = PathBuilder::stroke(px(1.2));
    for i in 0..=32 {
        let a = start + TAU * 0.8 * i as f32 / 32.;
        ticks.move_to(polar(a, 1.02));
        ticks.line_to(polar(a, if i % 4 == 0 { 1.085 } else { 1.05 }));
    }
    if let Ok(path) = ticks.build() {
        w.paint_path(path, alpha(t.muted, 0.62));
    }
    if amount > 0. {
        let mut sweep = PathBuilder::stroke(px(2.6));
        sweep.move_to(polar(start, 0.997));
        let segments = (r * turn / 5.).ceil().max(2.) as usize;
        for i in 1..=segments {
            sweep.line_to(polar(start + turn * i as f32 / segments as f32, 0.997));
        }
        if let Ok(path) = sweep.build() {
            w.paint_path(path, rgb(color));
        }
    }
    disc(w, polar(start + turn, 0.997), 3.4, rgb(color));
}

fn head(w: &mut Window, c: P, r: f32, t: Theme) {
    let rect = |x: f32, y: f32, width: f32, h: f32| {
        Bounds::new(
            c + point(px(x * r), px(y * r)),
            size(px(width * r), px(h * r)),
        )
    };
    w.paint_quad(fill(rect(-0.78, -0.16, 1.56, 0.33), rgb(0x040507)).corner_radii(px(6.)));
    w.paint_quad(
        fill(
            rect(-0.75, -0.14, 1.5, 0.27),
            linear_gradient(
                180.,
                linear_color_stop(rgb(0x555d67), 0.),
                linear_color_stop(rgb(0x23262c), 1.),
            ),
        )
        .corner_radii(px(4.)),
    );
    for x in [-0.61, 0.61] {
        disc(w, c + point(px(x * r), px(0.)), r * 0.052, rgb(0x1c2028));
        disc(w, c + point(px(x * r), px(0.)), r * 0.032, steel(t));
    }
    for x in [-0.32, 0., 0.32] {
        w.paint_quad(fill(rect(x - 0.108, -0.095, 0.216, 0.25), steel(t)).corner_radii(px(3.)));
        w.paint_quad(fill(rect(x - 0.023, -0.095, 0.046, 0.25), rgb(0x363b43)));
    }
}

pub(super) fn paint(
    at: Bounds<Pixels>,
    wow: f32,
    flutter: f32,
    phase: f32,
    t: Theme,
    w: &mut Window,
    cx: &App,
) {
    let width = f32::from(at.size.width);
    let height = f32::from(at.size.height);
    let r = (0.22 * width).min(height / 2.58).max(1.);
    let center = at.center() - point(px(0.), px(0.165 * r));
    let span = (width * 0.25).min(1.61 * r);
    let left = center - point(px(span), px(0.));
    let right = center + point(px(span), px(0.));
    let roller = |side: f32| center + point(px(side * (span + 0.55 * r)), px(1.075 * r));
    let arm = |side: f32| center + point(px(side * 0.982 * r), px(1.207 * r));
    head(w, center + point(px(0.), px(1.18 * r)), r, t);
    for c in [roller(-1.), roller(1.), arm(-1.), arm(1.)] {
        axle(w, c, r * 0.125, t);
    }
    let mut tape = PathBuilder::stroke(px(2.));
    let radius = r * 0.127;
    let down = point(px(0.), px(radius));
    let contact = |side: f32, n: u8| {
        let angle = TAU * n as f32 / 32.;
        roller(side) + point(px(side * radius * angle.cos()), px(radius * angle.sin()))
    };
    tape.move_to(left - point(px(0.86 * r), px(0.)));
    for i in 0..=8 {
        tape.line_to(contact(-1., i));
    }
    tape.line_to(arm(-1.) + down);
    tape.line_to(arm(1.) + down);
    for i in (0..=8).rev() {
        tape.line_to(contact(1., i));
    }
    tape.line_to(right + point(px(0.86 * r), px(0.)));
    if let Ok(path) = tape.build() {
        w.paint_path(path, rgb(0xce8756));
    }
    hub(w, cx, left, r, wow, phase, t.accent, t);
    hub(w, cx, right, r, flutter, phase + TAU / 12., t.secondary, t);
}
