//! Knob caps under one fixed studio light. The light stays put while the pointer turns, as it
//! does on hardware, so a cap needs a single sprite for all of its positions.
use super::pixels::{cached, hash, render, smooth, Pixel, SCALE};
use gpui::*;
use std::{cell::RefCell, collections::HashMap, f32::consts::TAU, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Cap {
    /// Turned aluminium over a knurled skirt.
    Spun,
    /// Satin black dish for backlit synthesizer panels.
    Halo,
    /// Glossy fluted phenolic with a cream line.
    Bakelite,
    /// Ivory dome.
    Pearl,
    /// Matte colored insert in a black collar.
    Console,
    /// Soft-touch grip with a deep tread.
    Rubber,
}

/// Radius of the cap inside its sprite, which leaves room for the cast shadow.
const RADIUS: f32 = 18.5;
const SPRITE: f32 = 60.;

impl Cap {
    /// Pointer color, chosen for contrast with the face of the cap.
    pub fn pointer(self, tint: u32) -> u32 {
        match self {
            Self::Spun => 0x14171c,
            Self::Pearl => 0x46311f,
            Self::Bakelite => 0xf6ead0,
            Self::Console => 0xffffff,
            Self::Halo | Self::Rubber => crate::ui::theme::mix(tint, 0xffffff, 0.45),
        }
    }

    /// Pointer extent as fractions of the cap radius.
    pub fn reach(self) -> (f32, f32) {
        match self {
            Self::Spun => (0.30, 0.76),
            Self::Halo => (0.52, 0.86),
            Self::Rubber => (0.40, 0.92),
            _ => (0.22, 0.90),
        }
    }

    fn shade(self, tint: u32, x: f32, y: f32) -> Pixel {
        let (r, angle) = (x.hypot(y), y.atan2(x));
        // Light arrives from above and slightly left.
        let lambert = (-0.42 * x - 0.91 * y) / RADIUS;
        let edge = |radius: f32| smooth(radius + 0.5, radius - 0.5, r);
        let ring = |radius: f32, width: f32| (1. - ((r - radius) / width).abs()).max(0.);
        let shadow = {
            let far = x.hypot(y - 4.5);
            let near = x.hypot(y - 1.5);
            0.46 * smooth(RADIUS + 9., RADIUS - 6., far) + 0.4 * smooth(RADIUS + 2.5, RADIUS, near)
        };
        let base = Pixel::gray(0., shadow.min(0.8));
        let body = match self {
            Self::Spun => {
                let tread = (angle * 60.).sin() * 0.5;
                let skirt = Pixel::hex(0x3a3e45)
                    .lit(lambert * 0.35 + tread * 0.30)
                    .faded(edge(RADIUS));
                // Concentric turning marks scatter light into opposed bright wedges.
                let sheen = |at: f32| ((angle - at).cos().abs()).powf(9.);
                let groove = hash((r * SCALE * 1.5) as i32, 0, 11) - 0.5;
                let level = 0.10 + 0.52 * sheen(-1.05) + 0.24 * sheen(0.45) + groove * 0.09;
                let face = Pixel::hex(0x9ea4ad)
                    .lit(level + lambert * 0.10)
                    .lit(ring(RADIUS * 0.82, 0.9) * 0.55 * (0.5 + lambert))
                    .faded(edge(RADIUS * 0.84));
                skirt.over(face)
            }
            Self::Halo => {
                let wall = Pixel::hex(0x23262d).lit(lambert * 0.42).faded(edge(RADIUS));
                let dish = Pixel::hex(0x17191f)
                    .lit(-lambert * 0.16 + 0.05 * (1. - r / RADIUS))
                    .faded(edge(RADIUS * 0.86));
                let lip = Pixel::gray(
                    1.,
                    ring(RADIUS * 0.90, 1.1) * (0.10 + 0.34 * lambert.max(0.)),
                );
                let spill = Pixel::hex(tint).faded(ring(RADIUS - 0.4, 1.) * 0.32);
                wall.over(dish).over(lip).over(spill)
            }
            Self::Bakelite => {
                let flute = (angle * 20.).cos();
                let outline = RADIUS - 0.55 + flute * 0.55;
                let wall = Pixel::hex(0x1b1817)
                    .lit(lambert * 0.36 + flute * 0.13)
                    .faded(smooth(outline + 0.5, outline - 0.5, r));
                let dome = Pixel::hex(0x201c1b)
                    .lit(lambert * 0.24)
                    .faded(edge(RADIUS * 0.78));
                let gloss =
                    Pixel::gray(1., 0.42 * smooth(7.5, 0., (x + 5.).hypot((y + 7.5) * 1.7)));
                let bevel = Pixel::gray(
                    1.,
                    ring(RADIUS * 0.78, 0.9) * (0.05 + 0.3 * lambert.max(0.)),
                );
                wall.over(dome).over(bevel).over(gloss)
            }
            Self::Pearl => {
                let wall = Pixel::hex(0xcbb994).lit(lambert * 0.40).faded(edge(RADIUS));
                let dome = Pixel::hex(0xeadfc6)
                    .lit(lambert * 0.30 - 0.10 * (r / RADIUS).powi(3))
                    .faded(edge(RADIUS * 0.84));
                let gloss =
                    Pixel::gray(1., 0.5 * smooth(8.5, 0., (x + 4.5).hypot((y + 7.5) * 1.6)));
                wall.over(dome).over(gloss)
            }
            Self::Console => {
                let tread = (angle * 36.).cos();
                let collar = Pixel::hex(0x1d1f24)
                    .lit(lambert * 0.34 + tread * 0.12)
                    .faded(edge(RADIUS));
                let insert = Pixel::hex(crate::ui::theme::mix(tint, 0x20242b, 0.30))
                    .lit(lambert * 0.30)
                    .faded(edge(RADIUS * 0.72));
                let bevel = Pixel::gray(
                    1.,
                    ring(RADIUS * 0.72, 0.9) * (0.08 + 0.4 * lambert.max(0.)),
                );
                collar.over(insert).over(bevel)
            }
            Self::Rubber => {
                let tread = smooth(-0.35, 0.35, (angle * 14.).cos());
                let outline = RADIUS - (1. - tread) * 1.3;
                let wall = Pixel::hex(0x2a2c31)
                    .lit(lambert * 0.32 - (1. - tread) * 0.36)
                    .faded(smooth(outline + 0.5, outline - 0.5, r));
                let top = Pixel::hex(0x24262b)
                    .lit(lambert * 0.20)
                    .faded(edge(RADIUS * 0.76));
                let accent = Pixel::hex(tint).faded(ring(RADIUS * 0.76, 0.9) * 0.55);
                wall.over(top).over(accent)
            }
        };
        base.over(body)
    }

    fn sprite(self, tint: u32, large: bool) -> Arc<RenderImage> {
        thread_local!(static CAPS: RefCell<HashMap<(Cap, u32, bool), Arc<RenderImage>>> = Default::default());
        // Uncolored caps share one sprite across every device.
        let key = match self {
            Self::Spun | Self::Bakelite | Self::Pearl => 0,
            _ => tint,
        };
        CAPS.with(|caps| {
            cached(caps, (self, key, large), || {
                let density = if large { SCALE * 1.6 } else { SCALE };
                render(SPRITE, SPRITE, density, |x, y| {
                    self.shade(tint, x - SPRITE * 0.5, y - SPRITE * 0.5)
                })
            })
        })
    }

    /// Paint the cap and its pointer. `angle` is measured clockwise from three o'clock.
    pub fn paint(self, center: Point<Pixels>, radius: f32, angle: f32, tint: u32, w: &mut Window) {
        let half = px(SPRITE * 0.5 * radius / RADIUS);
        let at = Bounds::new(center - point(half, half), size(half * 2., half * 2.));
        let _ = w.paint_image(
            at,
            at,
            Corners::default(),
            self.sprite(tint, radius > 22.),
            0,
            false,
        );
        let (from, to) = self.reach();
        let end = |reach: f32| {
            center
                + point(
                    px(angle.cos() * radius * reach),
                    px(angle.sin() * radius * reach),
                )
        };
        let mut line = |width: f32, color: Rgba| {
            let mut path = PathBuilder::stroke(px(width));
            path.move_to(end(from));
            path.line_to(end(to));
            if let Ok(path) = path.build() {
                w.paint_path(path, color);
            }
        };
        let color = self.pointer(tint);
        if matches!(self, Self::Halo | Self::Rubber) {
            line(radius * 0.32, crate::app::preview::alpha(tint, 0.35));
        }
        line((radius * 0.125).max(1.4), rgb(color));
    }
}

/// Sweep of a dial in radians for a 0..=1 value, from seven to five o'clock.
pub(crate) fn sweep(value: f32) -> f32 {
    TAU * (-0.625 + 0.75 * value)
}
