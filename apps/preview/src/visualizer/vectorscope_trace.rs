//! Accumulate stereo sample positions in one transparent texture. Nothing joins
//! two positions, even if they are in the same tap read.
use super::{goniometer::Mode, vectorscope::VectorscopeState, Params};
use gpui::RenderImage;
use image::{Frame, Rgba, RgbaImage};
use std::{cell::RefCell, sync::Arc};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Display {
    pub mode: Mode,
    gain: f32,
    persistence: f32,
    color: u32,
    radius: u32,
}

#[derive(Default)]
pub(super) struct Texture(RefCell<Option<(Display, Arc<RenderImage>)>>);

impl Texture {
    pub(super) fn invalidate(&mut self) {
        self.0.get_mut().take();
    }

    pub(super) fn frame(&self, state: &VectorscopeState, display: Display) -> Arc<RenderImage> {
        let mut cached = self.0.borrow_mut();
        if let Some((_, image)) = cached.as_ref().filter(|(key, _)| *key == display) {
            return image.clone();
        }
        let image = Arc::new(RenderImage::new([Frame::new(display.bitmap(state))]));
        *cached = Some((display, image.clone()));
        image
    }
}

impl Display {
    pub(super) fn new(p: &Params<'_>, color: u32, width: f32, height: f32) -> Self {
        Self {
            mode: match p.i("mode", 0) {
                1 => Mode::Xy,
                _ => Mode::Lissajous,
            },
            persistence: p.v("persistence", 0.6) as f32,
            gain: 10.0_f32.powf(p.v("gainDb", 0.0) as f32 / 20.0),
            color,
            // A smaller raster keeps isolated hits visible on compact panels.
            radius: if width < 600. || height < 560. {
                128
            } else {
                240
            },
        }
    }

    fn bitmap(self, state: &VectorscopeState) -> RgbaImage {
        // One texel per hit. Preserve the tint even in transparent texels
        // so the linear BGRA sampler doesn't dim isolated points.
        let size = self.radius * 2 + 1;
        let [b, g, r, _] = self.color.to_le_bytes();
        let mut image = RgbaImage::from_pixel(size, size, Rgba([b, g, r, 0]));
        let dot = |p: f32| (p * (size - 1) as f32).round_ties_even() as u32;
        for (pair, weight) in state.trail(self.persistence) {
            if pair == [0., 0.] {
                continue;
            }
            let (x, y) = self.mode.project(pair, self.gain);
            let pixel = image.get_pixel_mut(dot(x), dot(y));
            // A fresh hit uses the accent. Repeated hits approach white
            // without expanding into nearby, unoccupied positions.
            let repeat = pixel[3] as f32 / 255. * weight * 0.35;
            for channel in &mut pixel.0[..3] {
                *channel += ((255 - *channel) as f32 * repeat).round() as u8;
            }
            pixel[3] += ((255 - pixel[3]) as f32 * weight * 0.92).round() as u8;
        }
        image
    }
}

#[cfg(test)]
#[path = "../../tests/unit/visualizer/vectorscope_trace.rs"]
mod tests;
