//! Seamless relief tiles. They only add light and shade, so one tile suits every base color.
use super::pixels::{cached, hash, noise, render, smooth, Pixel, SCALE};
use gpui::*;
use std::{cell::RefCell, collections::HashMap, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Texture {
    /// Horizontal grinding marks on sheet metal.
    Brushed,
    /// Twill fibre weave.
    Weave,
    /// Powder coat; also dithers long gradients so they do not band.
    Grain,
    /// Oiled walnut, grain running vertically.
    Wood,
}

impl Texture {
    pub fn size(self) -> (f32, f32) {
        match self {
            Self::Brushed => (384., 96.),
            Self::Weave => (48., 48.),
            Self::Grain => (128., 128.),
            Self::Wood => (16., 320.),
        }
    }

    fn sprite(self) -> Arc<RenderImage> {
        thread_local!(static TILES: RefCell<HashMap<Texture, Arc<RenderImage>>> = Default::default());
        TILES.with(|tiles| {
            cached(tiles, self, || {
                let (w, h) = self.size();
                render(w, h, SCALE, |x, y| self.shade(x, y))
            })
        })
    }

    fn shade(self, x: f32, y: f32) -> Pixel {
        let relief =
            |v: f32, strength: f32| Pixel::gray(if v > 0. { 1. } else { 0. }, v.abs() * strength);
        match self {
            Self::Brushed => {
                // Every half point is its own scratch, long in x and hard-edged in y.
                let line = (y * 2.) as i32;
                let long = noise(x / 48., line as f32, (8, 192), 1);
                let short = noise(x / 12., line as f32, (32, 192), 2);
                let broad = noise(x / 96., y / 12., (4, 8), 3);
                relief(long * 0.9 + short * 0.6 + broad * 0.5 - 1., 0.095)
            }
            Self::Weave => {
                const TOW: f32 = 3.;
                let (i, j) = ((x / TOW) as i32, (y / TOW) as i32);
                let (u, v) = ((x / TOW).fract() - 0.5, (y / TOW).fract() - 0.5);
                let warp = (i + j).rem_euclid(4) < 2;
                let across = if warp { u } else { v };
                let crown = 1. - (across * 2.).powi(2);
                let light = if warp { 0.34 } else { -0.10 };
                relief(light * crown - 0.24 * (1. - crown), 0.24)
            }
            Self::Grain => {
                let fine = hash((x * 2.) as i32, (y * 2.) as i32, 4) - 0.5;
                relief(fine, 0.055)
            }
            Self::Wood => {
                let warp = noise(x / 8., y / 40., (2, 8), 5) * 5.;
                let rings = ((x + warp) * 1.5 + noise(x / 4., y / 80., (4, 4), 6) * 4.).sin();
                let fibre = noise(x * 1.5, y / 20., (24, 16), 7) - 0.5;
                let pores = smooth(0.78, 0.95, noise(x * 2., y / 8., (32, 40), 8));
                relief(rings * 0.22 + fibre * 0.5 - pores * 0.4, 0.62)
            }
        }
    }
}

/// Repeat a tile from the top left corner of `area`.
pub(super) fn tile(
    texture: Texture,
    area: Bounds<Pixels>,
    corners: Corners<Pixels>,
    w: &mut Window,
) {
    let sprite = texture.sprite();
    let (tw, th) = texture.size();
    let columns = (f32::from(area.size.width) / tw).ceil() as usize;
    let rows = (f32::from(area.size.height) / th).ceil() as usize;
    for row in 0..rows {
        for column in 0..columns {
            let at = Bounds::new(
                area.origin + point(px(tw * column as f32), px(th * row as f32)),
                size(px(tw), px(th)),
            );
            // Only the outer edge of the mosaic follows the plate's rounded corners.
            let keep = |yes: bool, radius: Pixels| if yes { radius } else { px(0.) };
            let (top, bottom) = (row == 0, row + 1 == rows);
            let (left, right) = (column == 0, column + 1 == columns);
            let radii = Corners {
                top_left: keep(top && left, corners.top_left),
                top_right: keep(top && right, corners.top_right),
                bottom_right: keep(bottom && right, corners.bottom_right),
                bottom_left: keep(bottom && left, corners.bottom_left),
            };
            // A failed atlas upload only loses the relief, never the control.
            let _ = w.paint_image(area.intersect(&at), at, radii, sprite.clone(), 0, false);
        }
    }
}
