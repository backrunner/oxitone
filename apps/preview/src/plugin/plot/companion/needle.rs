//! Moving-coil meter with a printed scale. The needle shows a slow average in dBFS.
use crate::{
    app::preview::alpha,
    plugin::{plot::graph::labels, skin::glow},
    ui::theme::{mix, Theme},
};
use gpui::*;

/// Printed scale. Spacing follows voltage below −20 dB, as on a mechanical meter.
const MARKS: [(f32, &str); 8] = [
    (-48., "48"),
    (-30., "30"),
    (-20., "20"),
    (-14., "14"),
    (-10., "10"),
    (-6., "6"),
    (-3., "3"),
    (0., "0"),
];
const RED: f32 = -6.;

/// Position on the printed arc, 0..=1 from the left stop to the right stop.
pub(super) fn deflection(db: f32) -> f32 {
    let volts = |db: f32| 10f32.powf(db / 34.);
    let (low, high) = (volts(-48.), volts(1.5));
    ((volts(db) - low) / (high - low)).clamp(-0.02, 1.02)
}

pub(super) fn paint(
    at: Bounds<Pixels>,
    level: f32,
    clipped: bool,
    t: Theme,
    w: &mut Window,
    cx: &mut App,
) {
    let (width, height) = (f32::from(at.size.width), f32::from(at.size.height));
    let width = width.min(height * 1.7);
    let height = height.min(width * 0.74);
    let at = Bounds::centered_at(at.center(), size(px(width), px(height)));
    let corner = Corners::all(px(6.));
    let paper = mix(0xf6e7c2, t.accent, 0.10);
    let ink = 0x2b2118;
    glow::pool(at.center(), width * 0.62, paper, 0.20, w);
    w.paint_quad(
        fill(
            at,
            linear_gradient(
                180.,
                linear_color_stop(rgb(mix(paper, 0xffffff, 0.30)), 0.),
                linear_color_stop(rgb(mix(paper, 0x8a5a20, 0.34)), 1.),
            ),
        )
        .corner_radii(corner),
    );
    // The pivot sits behind the cover, so the arc stays shallow in any aspect ratio.
    let radius = height * 0.70;
    let top = height * 0.25;
    let half = (width * 0.39 / radius).min(0.82).asin();
    let pivot = point(at.center().x, at.top() + px(top + radius));
    let angle = |v: f32| (v - 0.5) * 2. * half;
    let spot = |v: f32, r: f32| {
        let a = angle(v);
        pivot + point(px(a.sin() * r), px(-a.cos() * r))
    };
    let arc = |from: f32, to: f32, r: f32, stroke: f32, color: Rgba, w: &mut Window| {
        let mut path = PathBuilder::stroke(px(stroke));
        for i in 0..=40 {
            let p = spot(from + (to - from) * i as f32 / 40., r);
            if i == 0 {
                path.move_to(p);
            } else {
                path.line_to(p);
            }
        }
        if let Ok(path) = path.build() {
            w.paint_path(path, color);
        }
    };
    let red = 0xb3261e;
    w.with_content_mask(Some(ContentMask { bounds: at }), |w| {
        arc(0., deflection(RED), radius, 1.4, rgb(ink), w);
        arc(deflection(RED), 1., radius + 1.8, 5., rgb(red), w);
        for (db, label) in MARKS {
            let v = deflection(db);
            let color = if db >= RED { red } else { ink };
            let mut tick = PathBuilder::stroke(px(1.4));
            tick.move_to(spot(v, radius));
            tick.line_to(spot(v, radius + 8.));
            if let Ok(tick) = tick.build() {
                w.paint_path(tick, rgb(color));
            }
            labels::text(
                label,
                spot(v, radius + 16.) - point(px(0.), px(6.)),
                color,
                Some(at),
                w,
                cx,
            );
        }
        labels::text(
            "dBFS",
            point(at.center().x, at.top() + px(top + radius * 0.28)),
            ink,
            Some(at),
            w,
            cx,
        );
        let v = deflection(level);
        let mut stroke = |offset: f32, thick: f32, color: Rgba| {
            let shift = point(px(offset), px(offset));
            let mut path = PathBuilder::stroke(px(thick));
            path.move_to(spot(v, radius * 0.10) + shift);
            path.line_to(spot(v, radius + 5.) + shift);
            if let Ok(path) = path.build() {
                w.paint_path(path, color);
            }
        };
        stroke(3., 2.4, alpha(0x3a2408, 0.22));
        stroke(0., 1.5, rgb(0x17120d));
        // The black cover hides the movement.
        let cover = at.bottom() - px(height * 0.17);
        w.paint_quad(
            fill(
                Bounds::from_corners(point(at.left(), cover), at.bottom_right()),
                linear_gradient(
                    180.,
                    linear_color_stop(rgb(0x2d2a28), 0.),
                    linear_color_stop(rgb(0x100f0e), 1.),
                ),
            )
            .corner_radii(Corners {
                bottom_left: px(6.),
                bottom_right: px(6.),
                ..Default::default()
            }),
        );
        let lamp = point(at.right() - px(16.), cover + px(height * 0.085));
        if clipped {
            glow::dot(lamp, 3.4, 0xff4b3a, w);
        } else {
            w.paint_quad(
                fill(
                    Bounds::centered_at(lamp, size(px(7.), px(7.))),
                    rgb(0x4a1814),
                )
                .corner_radii(px(3.5)),
            );
        }
        labels::text("OVER", lamp - point(px(44.), px(6.)), 0x9a928a, None, w, cx);
    });
    // Reflection on the glass and the shadow of its frame.
    w.paint_quad(
        fill(
            Bounds::new(at.origin, size(at.size.width, at.size.height * 0.46)),
            linear_gradient(
                180.,
                linear_color_stop(alpha(0xffffff, 0.26), 0.),
                linear_color_stop(alpha(0xffffff, 0.02), 1.),
            ),
        )
        .corner_radii(corner),
    );
    w.paint_inset_shadows(
        at,
        corner,
        &[BoxShadow {
            color: alpha(0x2a1600, 0.62).into(),
            offset: point(px(0.), px(3.)),
            blur_radius: px(12.),
            spread_radius: px(0.),
            inset: true,
        }],
    );
}

#[cfg(test)]
#[path = "../../../../tests/unit/plugin/plot/needle.rs"]
mod tests;
