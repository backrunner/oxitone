//! A pair of triodes. Heater glow combines the Drive setting with the live output level.
use crate::{app::preview::alpha, plugin::skin::glow, ui::theme::Theme};
use gpui::*;

const HOT: u32 = 0xff7a1f;
const EMBER: u32 = 0xffc46a;

fn vertical(top: Rgba, bottom: Rgba) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(top, 0.),
        linear_color_stop(bottom, 1.),
    )
}

fn across(left: Rgba, right: Rgba) -> Background {
    linear_gradient(
        90.,
        linear_color_stop(left, 0.),
        linear_color_stop(right, 1.),
    )
}

pub(super) fn heat(drive: f32, level: f32) -> f32 {
    let live = ((level + 42.) / 36.).clamp(0., 1.);
    (0.34 + 0.30 * drive.clamp(0., 1.) + 0.36 * live).min(1.)
}

pub(super) fn paint(at: Bounds<Pixels>, drive: f32, level: f32, t: Theme, w: &mut Window) {
    let heat = heat(drive, level);
    let height = f32::from(at.size.height);
    let bulb = (height * 0.40).min(f32::from(at.size.width) * 0.27);
    // Chassis edge with a warm reflection.
    let shelf = at.bottom() - px(height * 0.13);
    let base = Bounds::from_corners(point(at.left(), shelf), at.bottom_right());
    w.paint_quad(fill(base, vertical(rgb(0x3b3632), rgb(0x171412))).corner_radii(px(4.)));
    for side in [-1., 1.] {
        let x = at.center().x + px(side * bulb * 0.72);
        w.with_content_mask(Some(ContentMask { bounds: at }), |w| {
            valve(point(x, shelf), bulb, height * 0.80, heat, t, w);
            glow::pool(point(x, shelf + px(6.)), bulb * 0.9, HOT, 0.34 * heat, w);
        });
    }
}

/// `foot` is the center of the valve where it meets the chassis.
fn valve(foot: Point<Pixels>, wide: f32, tall: f32, heat: f32, t: Theme, w: &mut Window) {
    let rect = |x: f32, y: f32, width: f32, height: f32| {
        Bounds::new(
            foot + point(px(x - width / 2.), px(-y - height)),
            size(px(width), px(height)),
        )
    };
    let center = |y: f32| foot - point(px(0.), px(y));
    let socket = tall * 0.10;
    glow::pool(center(tall * 0.42), wide * 1.5, HOT, 0.42 * heat, w);
    // Rear glass.
    let glass = rect(0., socket, wide, tall - socket);
    let dome = Corners {
        top_left: px(wide * 0.5),
        top_right: px(wide * 0.5),
        bottom_left: px(wide * 0.16),
        bottom_right: px(wide * 0.16),
    };
    w.paint_quad(
        fill(
            glass,
            vertical(alpha(0x9db4c4, 0.13), alpha(HOT, 0.10 + 0.16 * heat)),
        )
        .corner_radii(dome),
    );
    // Mica spacers and the ribbed anode.
    for y in [0.24, 0.70] {
        w.paint_quad(
            fill(rect(0., tall * y, wide * 0.76, 2.2), alpha(0xd8cfc0, 0.55)).corner_radii(px(1.)),
        );
    }
    let anode = rect(0., tall * 0.27, wide * 0.52, tall * 0.42);
    w.paint_quad(fill(anode, across(rgb(0x67625e), rgb(0x1d1b1a))).corner_radii(px(2.)));
    for i in 1..5 {
        let x = -wide * 0.26 + wide * 0.52 * i as f32 / 5.;
        w.paint_quad(fill(
            rect(x, tall * 0.27, 1., tall * 0.42),
            alpha(0x000000, 0.35),
        ));
    }
    // The heater shines through the slot in the anode and below it.
    let slot = rect(0., tall * 0.30, wide * 0.12, tall * 0.36);
    glow::pool(center(tall * 0.46), wide * 0.55, HOT, 0.75 * heat, w);
    w.paint_quad(
        fill(
            slot,
            vertical(
                alpha(HOT, 0.55 + 0.4 * heat),
                alpha(EMBER, 0.6 + 0.4 * heat),
            ),
        )
        .corner_radii(px(wide * 0.06)),
    );
    for x in [-0.09, 0.09] {
        let leg = [
            center(tall * 0.27) + point(px(wide * x), px(0.)),
            center(tall * 0.17) + point(px(wide * x * 0.5), px(0.)),
        ];
        glow::beam(&leg, EMBER, 1.0 + heat, w);
    }
    // Support posts and the silver getter flash under the dome.
    for x in [-0.31, 0.31] {
        w.paint_quad(fill(
            rect(wide * x, tall * 0.13, 1.4, tall * 0.60),
            alpha(0xb9b3aa, 0.55),
        ));
    }
    let flash = rect(0., tall * 0.80, wide * 0.82, tall * 0.17);
    w.paint_quad(
        fill(
            flash,
            vertical(alpha(0xdfe6ec, 0.50), alpha(0x5a5f66, 0.02)),
        )
        .corner_radii(Corners {
            top_left: px(wide * 0.40),
            top_right: px(wide * 0.40),
            bottom_left: px(wide * 0.10),
            bottom_right: px(wide * 0.10),
        }),
    );
    // Front glass: a cool rim and one tall highlight.
    w.paint_quad(outline(glass, alpha(0xdfeaf5, 0.24), BorderStyle::Solid).corner_radii(dome));
    w.paint_quad(
        fill(
            rect(-wide * 0.35, tall * 0.26, wide * 0.07, tall * 0.50),
            vertical(alpha(0xffffff, 0.46), alpha(0xffffff, 0.05)),
        )
        .corner_radii(px(wide * 0.035)),
    );
    w.paint_quad(
        fill(
            rect(0., 0., wide * 0.86, socket),
            across(rgb(0x4b4642), rgb(0x141211)),
        )
        .corner_radii(px(3.)),
    );
    w.paint_quad(fill(
        rect(0., socket - 1.5, wide * 0.86, 1.5),
        alpha(t.accent, 0.45),
    ));
}

#[cfg(test)]
#[path = "../../../../tests/unit/plugin/plot/valves.rs"]
mod tests;
