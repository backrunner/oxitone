//! The line display and waterfall share a logarithmic ruler and the same tilt reference.
use super::fft::hz_max;
use crate::{app::preview::alpha, plugin::plot::graph::labels::text, ui::theme::Theme};
use gpui::*;

#[derive(Clone, Copy, PartialEq)]
pub struct Frequency {
    max: f64,
    tilt: f64,
}

impl Frequency {
    pub fn new(rate: f64, tilt: f64) -> Self {
        Self {
            max: hz_max(rate),
            tilt,
        }
    }

    pub fn hz(self, u: f32) -> f64 {
        20. * (self.max / 20.).powf(f64::from(u.clamp(0., 1.)))
    }

    pub fn position(self, hz: f64) -> Option<f32> {
        (20. ..=self.max)
            .contains(&hz)
            .then(|| ((hz / 20.).ln() / (self.max / 20.).ln()) as f32)
    }

    pub fn offset(self, hz: f64) -> f32 {
        (self.tilt * (hz / 1000.).log2()) as f32
    }

    fn ticks(self, size: f32, vertical: bool) -> Vec<(f32, Option<String>)> {
        let gap = if vertical { 18. } else { 31. };
        let mut last = -gap;
        let mut list = Vec::new();
        for scale in [10, 100, 1000, 10_000] {
            for factor in 1..10 {
                let freq = factor * scale;
                let Some(u) = self.position(f64::from(freq)) else {
                    continue;
                };
                if u >= 1. - f32::EPSILON {
                    continue;
                }
                let pos = u * size;
                let major = matches!(factor, 1 | 2 | 5) && pos - last >= gap && size - pos >= gap;
                let label = major.then(|| {
                    last = pos;
                    if freq >= 1000 {
                        format!("{}k", freq / 1000)
                    } else {
                        freq.to_string()
                    }
                });
                list.push((u, label));
            }
        }
        let label = if self.max % 1000. == 0. {
            format!("{}k", self.max as u32 / 1000)
        } else {
            format!("{:.1}k", self.max / 1000.)
        };
        list.push((1., Some(label)));
        list
    }

    pub fn axis(self, at: Bounds<Pixels>, vertical: bool, t: Theme, w: &mut Window, cx: &mut App) {
        let span = if vertical {
            at.size.height
        } else {
            at.size.width
        };
        for (u, tick) in self.ticks(span.into(), vertical) {
            if vertical {
                let Some(tick) = tick else {
                    continue;
                };
                let pos = at.origin + point(px(0.), at.size.height * (1. - u));
                w.paint_quad(fill(
                    Bounds::new(pos, size(at.size.width, px(1.))),
                    alpha(t.border, 0.29),
                ));
                text(&tick, pos - point(px(32.), px(6.)), t.muted, None, w, cx);
            } else {
                let pos = at.origin + point(at.size.width * u, px(0.));
                let intensity = if tick.is_some() { 0.63 } else { 0.23 };
                w.paint_quad(fill(
                    Bounds::new(pos, size(px(1.), at.size.height)),
                    alpha(t.border, intensity),
                ));
                if let Some(tick) = tick {
                    text(
                        &tick,
                        pos + point(px(0.), at.size.height + px(6.)),
                        t.muted,
                        Some(at),
                        w,
                        cx,
                    );
                }
            }
        }
    }
}

pub fn crosshair(at: Bounds<Pixels>, hover: (f32, f32), color: u32, w: &mut Window) {
    let color = alpha(color, 0.73);
    w.paint_quad(fill(
        Bounds::new(
            at.origin + point(at.size.width * hover.0, px(0.)),
            size(px(1.), at.size.height),
        ),
        color,
    ));
    w.paint_quad(fill(
        Bounds::new(
            at.origin + point(px(0.), at.size.height * hover.1),
            size(at.size.width, px(1.)),
        ),
        color,
    ));
}

#[cfg(test)]
#[path = "../../tests/unit/visualizer/frequency_axis.rs"]
mod tests;
