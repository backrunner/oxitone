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
    let bulb = (height * 0.36).min(f32::from(at.size.width) * 0.255);
    // Chassis edge with a warm reflection.
    let shelf = at.bottom() - px(height * 0.09);
    let base = Bounds::from_corners(point(at.left(), shelf), at.bottom_right());
    w.paint_quad(fill(base, vertical(rgb(0x282425), rgb(0x0e0d0e))).corner_radii(px(4.)));
    w.paint_quad(fill(
        Bounds::new(base.origin, size(base.size.width, px(1.))),
        alpha(0xffecd3, 0.25),
    ));
    for side in [-1., 1.] {
        let x = at.center().x + px(side * bulb * 0.76);
        w.with_content_mask(Some(ContentMask { bounds: at }), |w| {
            valve(point(x, shelf), bulb, height * 0.84, heat, t, w);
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
    glow::pool(center(tall * 0.42), wide * 1.22, HOT, 0.32 * heat, w);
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
            vertical(alpha(0xa2bedc, 0.16), alpha(HOT, 0.07 + 0.21 * heat)),
        )
        .corner_radii(dome),
    );
    // Mica spacers and the ribbed anode.
    for y in [0.24, 0.70] {
        w.paint_quad(
            fill(rect(0., tall * y, wide * 0.76, 2.2), alpha(0xd8cfc0, 0.55)).corner_radii(px(1.)),
        );
    }
    let anode = rect(0., tall * 0.27, wide * 0.56, tall * 0.42);
    w.paint_quad(fill(anode, across(rgb(0x494746), rgb(0x171516))).corner_radii(px(2.)));
    for i in 1..5 {
        let x = -wide * 0.26 + wide * 0.52 * i as f32 / 5.;
        w.paint_quad(fill(
            rect(x, tall * 0.27, 1., tall * 0.42),
            alpha(0x000000, 0.35),
        ));
    }
    // The heater shines through the slot in the anode and below it.
    let slot = rect(0., tall * 0.29, wide * 0.17, tall * 0.38);
    glow::pool(center(tall * 0.46), wide * 0.55, HOT, 0.75 * heat, w);
    w.paint_quad(
        fill(
            slot,
            vertical(
                alpha(0xfa4812, 0.37 + 0.6 * heat),
                alpha(HOT, 0.53 + 0.46 * heat),
            ),
        )
        .corner_radii(px(wide * 0.06)),
    );
    // A single continuous filament behind the fine grid, with no per-wire glow.
    let filament = rect(0., tall * 0.275, wide * 0.039, tall * 0.40);
    w.paint_quad(
        fill(
            filament,
            vertical(
                alpha(0xffbd7e, 0.4 + 0.6 * heat),
                alpha(0xfff6cc, 0.75 + 0.25 * heat),
            ),
        )
        .corner_radii(px(1.)),
    );
    let mut grid = PathBuilder::stroke(px(0.8));
    for i in 1..15 {
        let y = center(tall * (0.286 + 0.026 * i as f32));
        grid.move_to(y - point(px(wide * 0.135), px(0.)));
        grid.line_to(y + point(px(wide * 0.135), px(0.)));
    }
    if let Ok(wires) = grid.build() {
        w.paint_path(wires, alpha(0x2f1a09, 0.68));
    }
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
    let silver = (wide * 0.43).min(tall * 0.2);
    let flash = rect(0., tall * 0.979 - silver, silver * 2., silver);
    w.paint_quad(
        fill(
            flash,
            vertical(alpha(0xdfe6ec, 0.61), alpha(0x5a5f66, 0.01)),
        )
        .corner_radii(Corners {
            top_left: px(silver),
            top_right: px(silver),
            bottom_left: px(0.),
            bottom_right: px(0.),
        }),
    );
    // Front glass: a cool rim and one tall highlight.
    w.paint_quad(outline(glass, alpha(0xdfeaf5, 0.24), BorderStyle::Solid).corner_radii(dome));
    w.paint_quad(
        fill(
            rect(-wide * 0.4, tall * 0.16, wide * 0.05, tall * 0.60),
            vertical(alpha(0xffffff, 0.46), alpha(0xffffff, 0.05)),
        )
        .corner_radii(px(wide * 0.035)),
    );
    w.paint_quad(
        fill(
            rect(wide * 0.418, tall * 0.12, wide * 0.021, tall * 0.58),
            vertical(alpha(0xffffff, 0.01), alpha(0xffd6ac, 0.55)),
        )
        .corner_radii(px(1.)),
    );
    w.paint_quad(
        fill(
            rect(0., 0., wide * 0.86, socket),
            across(rgb(0x4b4642), rgb(0x141211)),
        )
        .corner_radii(px(3.)),
    );
    for y in [socket * 0.22, socket * 0.43] {
        w.paint_quad(fill(rect(0., y, wide * 0.87, 1.), alpha(0xb3ae9f, 0.34)));
    }
    w.paint_quad(fill(
        rect(0., socket - 1.5, wide * 0.86, 1.5),
        alpha(t.accent, 0.45),
    ));
}

#[cfg(test)]
#[path = "../../../../tests/unit/plugin/plot/valves.rs"]
mod tests;
