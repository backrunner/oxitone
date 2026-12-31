//! Calibrated sample amplitude, waveform and time ruler. The split trigger uses the left lane.
use super::oscilloscope::channels;
use crate::{app::preview::alpha, plugin::plot::graph::labels::text, ui::theme::Theme};
use gpui::*;

#[derive(Clone, Copy)]
pub struct Scope {
    pub mode: i32,
    pub gain: f32,
    pub span_ms: f64,
    pub beat_ms: Option<f64>,
    pub hover: Option<(f32, f32)>,
}

impl Scope {
    pub fn height(self) -> f32 {
        if self.mode == 1 {
            0.44
        } else {
            1.
        }
    }

    pub fn draw(
        self,
        frames: &[[f32; 2]],
        at: Bounds<Pixels>,
        t: Theme,
        w: &mut Window,
        cx: &mut App,
    ) {
        self.timeline(at, t, w, cx);
        for (ch, color) in [t.accent, t.secondary].into_iter().enumerate() {
            let h = self.height();
            let center = if ch == 0 { h * 0.5 } else { 1. - h * 0.5 };
            if ch == 0 || self.mode == 1 {
                self.ruler(at, center, t, w, cx);
            }
            w.with_content_mask(Some(ContentMask { bounds: at }), |w| {
                paint_channel(
                    at,
                    frames,
                    |s| (channels(s, self.mode)[ch] * self.gain).clamp(-1., 1.),
                    center,
                    0.5 * h,
                    color,
                    w,
                );
            });
        }
        if let Some((x, _)) = self.hover {
            let p = at.origin + point(at.size.width * x, px(0.));
            w.paint_quad(fill(
                Bounds::new(p, size(px(1.), at.size.height)),
                alpha(t.text, 0.65),
            ));
        }
    }

    fn ruler(self, at: Bounds<Pixels>, center: f32, t: Theme, w: &mut Window, cx: &mut App) {
        let h = self.height();
        for i in -4..=4_i32 {
            let v = i as f32 / 4.;
            let pos = at.origin + point(px(0.), at.size.height * (center - h * 0.5 * v));
            w.paint_quad(fill(
                Bounds::new(pos, size(at.size.width, px(1.))),
                alpha(
                    t.border,
                    if i == 0 {
                        1.
                    } else if i % 2 == 0 {
                        0.55
                    } else {
                        0.26
                    },
                ),
            ));
            if i == 0 || i.abs() == 4 || i.abs() == 2 && at.size.height * h > px(145.) {
                let label = if i == 0 {
                    "0".to_owned()
                } else {
                    format!("{:+.2}", v / self.gain)
                };
                text(&label, pos - point(px(37.), px(6.)), t.muted, None, w, cx);
            }
        }
    }

    fn timeline(self, at: Bounds<Pixels>, t: Theme, w: &mut Window, cx: &mut App) {
        let parts = if at.size.width < px(490.) { 4 } else { 8 };
        for i in 0..=parts * 4 {
            let x = i as f32 / (parts * 4) as f32;
            let pos = at.origin + point(at.size.width * x, px(0.));
            w.paint_quad(fill(
                Bounds::new(pos, size(px(1.), at.size.height)),
                alpha(t.border, if i % 4 == 0 { 0.69 } else { 0.21 }),
            ));
            if i % 4 == 0 {
                let ms = f64::from(x) * self.span_ms;
                let label = match self.beat_ms {
                    Some(beat) => format!("{:.3} b", ms / beat),
                    None if self.span_ms < 10. => format!("{ms:.2} ms"),
                    None => format!("{ms:.1} ms"),
                };
                text(
                    &label,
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

fn paint_channel(
    at: Bounds<Pixels>,
    frames: &[[f32; 2]],
    sample: impl Fn([f32; 2]) -> f32,
    center_y: f32,
    amp_scale: f32,
    color: u32,
    window: &mut Window,
) {
    if frames.len() < 2 {
        return;
    }
    let pixels = (f32::from(at.size.width) * window.scale_factor()).ceil();
    let columns = (pixels as usize).clamp(64, 2048);
    let values = waveform(frames, columns, sample);
    let mut path =
        crate::plugin::plot::signal::stroke(if frames.len() > columns { 1.1 } else { 1.45 });
    for (i, (x, value)) in values.into_iter().enumerate() {
        let pos = at.origin
            + point(
                at.size.width * x,
                at.size.height * (center_y - value * amp_scale),
            );
        if i == 0 {
            path.move_to(pos);
        } else {
            path.line_to(pos);
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, alpha(color, if amp_scale == 0.5 { 0.85 } else { 1. }));
    }
}

/// Keep the temporal order and exact positions of both extrema in a display column.
/// Joining all maxima and then all minima creates two fictitious waveforms on slow ramps.
fn waveform(
    frames: &[[f32; 2]],
    columns: usize,
    sample: impl Fn([f32; 2]) -> f32,
) -> Vec<(f32, f32)> {
    let n = frames.len();
    let pos = |i: usize| i as f32 / (n - 1) as f32;
    if n <= columns * 2 {
        return frames
            .iter()
            .enumerate()
            .map(|(i, &s)| (pos(i), sample(s)))
            .collect();
    }
    let mut points = Vec::with_capacity(columns * 2 + 2);
    points.push((0., sample(frames[0])));
    for col in 0..columns {
        let start = 1 + col * (n - 2) / columns;
        let end = 1 + (col + 1) * (n - 2) / columns;
        let mut lo = (start, sample(frames[start]));
        let mut hi = lo;
        for (offset, &frame) in frames[start + 1..end].iter().enumerate() {
            let v = sample(frame);
            if v < lo.1 {
                lo = (start + 1 + offset, v);
            }
            if v >= hi.1 {
                hi = (start + 1 + offset, v);
            }
        }
        if hi.0 < lo.0 {
            std::mem::swap(&mut lo, &mut hi);
        }
        points.push((pos(lo.0), lo.1));
        if lo.0 != hi.0 {
            points.push((pos(hi.0), hi.1));
        }
    }
    points.push((1., sample(frames[n - 1])));
    points
}

#[cfg(test)]
#[path = "../../tests/unit/visualizer/oscilloscope_plot.rs"]
mod tests;
