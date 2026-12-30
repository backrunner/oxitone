//! One GPU image per waterfall, with a calibrated color key and sample-clock ruler.
use super::{
    fft::{format_hz, hz_to_note},
    frequency_axis::{crosshair, Frequency},
    plot_area::{readings, PlotArea},
    spectrogram::{Analysis, SpectrogramState, BANDS, COLUMNS},
    Params,
};
use crate::{
    plugin::{panel::window::PluginWindow, plot::graph::labels::text},
    ui::theme::Theme,
};
use ::image::{Frame, Rgba, RgbaImage};
use gpui::{prelude::*, *};
use std::sync::Arc;

const PLOT: PlotArea = PlotArea {
    left: 38.,
    top: 14.,
    right: 55.,
    bottom: 28.,
};

/// GPUI re-composes this panel on hover and parameter drags between FFT hops.
/// Hold only the current image, scoped to its analysis history.
#[derive(Default)]
pub(super) struct Texture(std::cell::RefCell<Option<Bitmap>>);

struct Bitmap {
    floor: f32,
    frequency: Frequency,
    palette: (i32, bool),
    image: Arc<RenderImage>,
}

impl Texture {
    pub(super) fn invalidate(&mut self) {
        self.0.get_mut().take();
    }

    fn frame(&self, state: &SpectrogramState, scale: &Scale, freq: Frequency) -> Arc<RenderImage> {
        let mut cached = self.0.borrow_mut();
        if let Some(old) = cached.as_ref().filter(|old| {
            old.floor == scale.floor && old.palette == scale.palette && old.frequency == freq
        }) {
            return old.image.clone();
        }
        let image = scale.bitmap(state, freq);
        *cached = Some(Bitmap {
            floor: scale.floor,
            palette: scale.palette,
            frequency: freq,
            image: image.clone(),
        });
        image
    }
}

#[derive(Clone, Copy)]
struct Scale {
    floor: f32,
    colors: [u32; 256],
    palette: (i32, bool),
}

impl Scale {
    fn new(p: &Params<'_>, t: Theme) -> Self {
        let palette = p.i("palette", 0);
        Self {
            floor: p.v("floorDb", -84.) as f32,
            palette: (palette, t.dark),
            colors: std::array::from_fn(|i| heat_color(i as f32 / 255., palette, t.dark)),
        }
    }

    fn bitmap(&self, state: &SpectrogramState, freq: Frequency) -> Arc<RenderImage> {
        // GPUI's Metal atlas expects BGRA bytes and discards unreferenced frames.
        let mut pixels = RgbaImage::new(COLUMNS as u32, BANDS as u32);
        let start = COLUMNS - state.columns.len();
        for y in 0..BANDS {
            let band = BANDS - 1 - y;
            let offset = freq.offset(band_hz(freq, band));
            for (i, data) in state.columns.iter().enumerate() {
                let level = ((data[band] + offset - self.floor) / -self.floor).clamp(0., 1.);
                let rgb = self.colors[(level * 255.).round() as usize];
                let [b, g, r, _] = rgb.to_le_bytes();
                pixels.put_pixel((start + i) as u32, y as u32, Rgba([b, g, r, 255]));
            }
        }
        Arc::new(RenderImage::new([Frame::new(pixels)]))
    }

    fn legend(&self, at: Bounds<Pixels>, t: Theme, w: &mut Window, cx: &mut App) {
        let origin = at.top_right() + point(px(10.), px(0.));
        // Four continuous spans use the same five color stops as the image.
        let step = at.size.height / 4.;
        for i in 0..4 {
            let pos = origin + point(px(0.), step * i as f32);
            let stop = |j| {
                rgb(heat_color(
                    1. - j as f32 / 4.,
                    self.palette.0,
                    self.palette.1,
                ))
            };
            w.paint_quad(fill(
                Bounds::new(pos, size(px(7.), step)),
                linear_gradient(
                    180.,
                    linear_color_stop(stop(i), 0.),
                    linear_color_stop(stop(i + 1), 1.),
                ),
            ));
        }
        let divisions = if at.size.height >= px(225.) { 6 } else { 4 };
        for i in 0..=divisions {
            let frac = i as f32 / divisions as f32;
            let label = format!("{:.0}", if i == 0 { 0. } else { self.floor * frac });
            let pos = origin + point(px(12.), at.size.height * frac - px(6.));
            text(&label, pos, t.muted, None, w, cx);
        }
    }
}

pub fn view(
    state: Option<&SpectrogramState>,
    p: &Params<'_>,
    sample_rate: f64,
    this: &PluginWindow,
    cx: &Context<PluginWindow>,
) -> Div {
    let t = this.screen_theme();
    let hover = this.visualizer_hover;
    let a = state
        .and_then(SpectrogramState::settings)
        .unwrap_or_else(|| Analysis::new(sample_rate, p));
    let tilt = p.v("tiltDb", 3.);
    let freq = Frequency::new(a.sample_rate, tilt);
    let scale = Scale::new(p, t);
    let bitmap = state
        .filter(|s| !s.columns.is_empty())
        .map(|s| s.texture.frame(s, &scale, freq));
    let mode = match a.mode {
        1 => "Mid",
        2 => "Side",
        _ => "Stereo",
    };
    let readout = if let Some((x, y)) = hover {
        let probe = state.and_then(|s| s.probe(x, y));
        probe.map_or_else(
            || "—".to_owned(),
            |(col, band, db)| {
                let hz = band_hz(freq, band);
                let time = (COLUMNS - 1 - col) as f32 * a.span() / COLUMNS as f32;
                format!(
                    "−{time:.2} s   {}   {}   {db:.1} dBFS",
                    format_hz(hz),
                    hz_to_note(hz)
                )
            },
        )
    } else {
        format!("{mode}   {} pt   {:.1} s", a.size, a.span())
    };
    div()
        .w_full()
        .flex()
        .flex_col()
        .flex_grow(1.)
        .child(
            readings(t)
                .child(readout)
                .child(format!("Tilt {tilt:+.1} dB/oct")),
        )
        .child(PLOT.interactive(
            "visualizer-spectrogram-canvas",
            this.plot_height(260., 196.),
            this,
            cx,
            move |at, w, cx| {
                if let Some(texture) = bitmap {
                    if let Err(e) = w.paint_image(at, at, Corners::default(), texture, 0, false) {
                        eprintln!("Could not draw spectrogram: {e}");
                    }
                }
                freq.axis(at, true, t, w, cx);
                scale.legend(at, t, w, cx);
                let steps = if at.size.width < px(480.) { 4 } else { 8 };
                for i in 0..=steps {
                    let u = i as f32 / steps as f32;
                    let pos = at.bottom_left() + point(at.size.width * u, px(6.));
                    let label = if i == steps {
                        "Now".to_owned()
                    } else {
                        format!("−{:.1} s", (1. - u) * a.span())
                    };
                    text(&label, pos, t.muted, Some(at), w, cx);
                }
                if let Some(hover) = hover {
                    crosshair(at, hover, 0xffffff, w);
                }
            },
        ))
}

fn band_hz(freq: Frequency, band: usize) -> f64 {
    freq.hz(band as f32 / (BANDS - 1) as f32)
}

fn heat_color(u: f32, palette: i32, dark: bool) -> u32 {
    let stops: &[u32] = match palette {
        1 => &[0x0d1b2a, 0x1b4965, 0x2a9d8f, 0x69c7b8, 0xe8faf6],
        2 => {
            if dark {
                &[0x121417, 0x3b424d, 0x7c8796, 0xc3cbd4, 0xf5f7fa]
            } else {
                &[0xf0f3f7, 0xbec7d4, 0x7a8596, 0x3a4352, 0x11151c]
            }
        }
        _ => &[0x140b24, 0x5c186e, 0xb8365b, 0xee7b30, 0xf8e16c],
    };
    let scaled = u.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let idx = (scaled.floor() as usize).min(stops.len() - 2);
    crate::ui::theme::mix(stops[idx], stops[idx + 1], scaled - idx as f32)
}

#[cfg(test)]
#[path = "../../tests/unit/visualizer/spectrogram_view.rs"]
mod tests;
