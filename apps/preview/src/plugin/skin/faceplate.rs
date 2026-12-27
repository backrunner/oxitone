//! The plate behind a device's controls, painted once below all of its content.
use super::{
    glow,
    identity::{Finish, Identity},
    palette,
    texture::{tile, Texture},
};
use crate::{app::preview::alpha, ui::theme::mix};
use gpui::{prelude::*, *};

/// Width of each walnut cheek. The panel lays its content out between them.
const CHEEK: f32 = 14.;

impl Finish {
    /// Space taken from both sides of the window by this enclosure.
    pub fn cheeks(self) -> f32 {
        if self == Self::Walnut {
            CHEEK
        } else {
            0.
        }
    }
}

pub(crate) fn view(identity: Identity, dark: bool, cheek: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |at, _, w, _| paint(identity, dark, cheek, at, w),
    )
    .absolute()
    .inset_0()
    .size_full()
}

fn vertical(top: impl Into<Hsla>, bottom: impl Into<Hsla>) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(top.into(), 0.),
        linear_color_stop(bottom.into(), 1.),
    )
}

fn paint(identity: Identity, dark: bool, cheek: f32, at: Bounds<Pixels>, w: &mut Window) {
    let base = palette::plate(identity, dark);
    let (lift, drop) = if dark { (0.055, 0.30) } else { (0.45, 0.05) };
    w.paint_quad(fill(
        at,
        vertical(
            rgb(mix(base, 0xffffff, lift)),
            rgb(mix(base, 0x000000, drop)),
        ),
    ));
    let (width, height) = (f32::from(at.size.width), f32::from(at.size.height));
    let spot = |x: f32, y: f32| at.origin + point(px(width * x), px(height * y));
    w.with_content_mask(Some(ContentMask { bounds: at }), |w| {
        let texture = match identity.finish {
            Finish::Aurora => {
                let strength = if dark { 0.20 } else { 0.24 };
                glow::pool(spot(0.10, 0.92), width * 0.42, identity.accent, strength, w);
                glow::pool(spot(0.94, 0.78), width * 0.40, identity.second, strength, w);
                Texture::Grain
            }
            Finish::Glass => {
                let strength = if dark { 0.08 } else { 0.10 };
                glow::pool(spot(0.5, 1.05), width * 0.5, identity.accent, strength, w);
                Texture::Grain
            }
            Finish::Steel => Texture::Brushed,
            Finish::Carbon => {
                glow::pool(spot(0.5, 1.1), width * 0.45, identity.accent, 0.10, w);
                Texture::Weave
            }
            Finish::Graphite | Finish::Walnut => Texture::Grain,
        };
        tile(texture, at, Corners::default(), w);
        if cheek > 0. {
            cheeks(at, cheek, w);
        }
    });
}

fn cheeks(at: Bounds<Pixels>, wide: f32, w: &mut Window) {
    let wide = px(wide);
    for left in [true, false] {
        let x = if left { at.left() } else { at.right() - wide };
        let board = Bounds::new(point(x, at.top()), size(wide, at.size.height));
        let (near, far) = (rgb(0x7a4a2b), rgb(0x4a2a18));
        w.paint_quad(fill(
            board,
            linear_gradient(
                90.,
                linear_color_stop(if left { near } else { far }, 0.),
                linear_color_stop(if left { far } else { near }, 1.),
            ),
        ));
        tile(Texture::Wood, board, Corners::default(), w);
        // The metal panel sits slightly proud of the wood.
        let seam = if left {
            board.right() - px(1.)
        } else {
            board.left()
        };
        w.paint_quad(fill(
            Bounds::new(point(seam, at.top()), size(px(1.), at.size.height)),
            alpha(0x000000, 0.55),
        ));
        let glint = if left {
            board.right()
        } else {
            board.left() - px(1.)
        };
        w.paint_quad(fill(
            Bounds::new(point(glint, at.top()), size(px(1.), at.size.height)),
            alpha(0xffffff, 0.12),
        ));
    }
}

/// Cap screw used at the ends of rack faceplates.
pub(crate) fn screw(center: Point<Pixels>, angle: f32, w: &mut Window) {
    let disc = |r: f32| Bounds::new(center - point(px(r), px(r)), size(px(r * 2.), px(r * 2.)));
    w.paint_quad(fill(disc(6.), alpha(0x000000, 0.45)).corner_radii(px(6.)));
    w.paint_quad(fill(disc(5.), vertical(rgb(0xb9bec7), rgb(0x50555e))).corner_radii(px(5.)));
    w.paint_quad(fill(disc(4.2), vertical(rgb(0x7b818b), rgb(0x989ea8))).corner_radii(px(4.2)));
    let mut slot = PathBuilder::stroke(px(1.3));
    let reach = point(px(angle.cos() * 3.2), px(angle.sin() * 3.2));
    slot.move_to(center - reach);
    slot.line_to(center + reach);
    if let Ok(slot) = slot.build() {
        w.paint_path(slot, alpha(0x16181c, 0.9));
    }
}
