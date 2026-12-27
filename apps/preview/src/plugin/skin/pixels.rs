//! Pixel buffers, periodic noise and the sprite cache behind every material.
use gpui::RenderImage;
use image::{Frame, Rgba, RgbaImage};
use std::{cell::RefCell, collections::HashMap, hash::Hash, sync::Arc};

/// Sprites are drawn for a Retina backing store and minified evenly on a 1x display.
pub(super) const SCALE: f32 = 2.;

/// Straight-alpha color, each channel in 0..=1.
#[derive(Clone, Copy)]
pub(super) struct Pixel {
    pub rgb: [f32; 3],
    pub a: f32,
}

impl Pixel {
    pub const CLEAR: Self = Self::gray(0., 0.);

    pub const fn gray(level: f32, a: f32) -> Self {
        Self { rgb: [level; 3], a }
    }

    pub fn hex(color: u32) -> Self {
        let channel = |shift: u32| ((color >> shift) & 0xff) as f32 / 255.;
        Self {
            rgb: [channel(16), channel(8), channel(0)],
            a: 1.,
        }
    }

    /// Brighten (positive) or darken (negative) by a fraction of the remaining range.
    pub fn lit(self, amount: f32) -> Self {
        let toward = if amount > 0. { 1. } else { 0. };
        let k = amount.abs().min(1.);
        Self {
            rgb: self.rgb.map(|c| c + (toward - c) * k),
            a: self.a,
        }
    }

    pub fn faded(self, a: f32) -> Self {
        Self {
            a: self.a * a.clamp(0., 1.),
            ..self
        }
    }

    /// `top` composited over `self`.
    pub fn over(self, top: Self) -> Self {
        let a = top.a + self.a * (1. - top.a);
        if a <= 0. {
            return Self::CLEAR;
        }
        let mut rgb = [0.; 3];
        for (i, value) in rgb.iter_mut().enumerate() {
            *value = (top.rgb[i] * top.a + self.rgb[i] * self.a * (1. - top.a)) / a;
        }
        Self { rgb, a }
    }
}

/// Render `shade(x, y)` at `density` pixels per point, with coordinates in points, measured from the sprite's corner.
pub(super) fn render(
    width: f32,
    height: f32,
    density: f32,
    shade: impl Fn(f32, f32) -> Pixel,
) -> Arc<RenderImage> {
    let (w, h) = ((width * density) as u32, (height * density) as u32);
    let mut pixels = RgbaImage::new(w, h);
    for (x, y, out) in pixels.enumerate_pixels_mut() {
        let p = shade((x as f32 + 0.5) / density, (y as f32 + 0.5) / density);
        let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
        // The Metal atlas expects BGRA.
        *out = Rgba([byte(p.rgb[2]), byte(p.rgb[1]), byte(p.rgb[0]), byte(p.a)]);
    }
    Arc::new(RenderImage::new([Frame::new(pixels)]))
}

/// Look up a sprite, rendering it on first use. Each cache belongs to the UI thread.
pub(super) fn cached<K: Eq + Hash>(
    cache: &RefCell<HashMap<K, Arc<RenderImage>>>,
    key: K,
    build: impl FnOnce() -> Arc<RenderImage>,
) -> Arc<RenderImage> {
    cache.borrow_mut().entry(key).or_insert_with(build).clone()
}

pub(super) fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(0x9e37_79b1)
        .wrapping_add((y as u32).wrapping_mul(0x85eb_ca77))
        .wrapping_add(seed.wrapping_mul(0xc2b2_ae3d));
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.
}

/// Smooth value noise in 0..=1 that repeats after `period` lattice cells, so tiles have no seam.
pub(super) fn noise(x: f32, y: f32, period: (i32, i32), seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3. - 2. * t);
    let (tx, ty) = (ease(x - x0), ease(y - y0));
    let at = |dx: i32, dy: i32| {
        hash(
            (x0 as i32 + dx).rem_euclid(period.0),
            (y0 as i32 + dy).rem_euclid(period.1),
            seed,
        )
    };
    let row = |dy: i32| at(0, dy) + (at(1, dy) - at(0, dy)) * tx;
    row(0) + (row(1) - row(0)) * ty
}

pub(super) fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
