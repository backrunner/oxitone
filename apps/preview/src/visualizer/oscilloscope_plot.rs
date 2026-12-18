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
    let columns = (f32::from(at.size.width).ceil() as usize).clamp(64, 2048);
    if frames.len() <= columns * 2 {
        let denom = (frames.len() - 1) as f32;
        crate::plugin::plot::visuals::trace(
            at,
            frames
                .iter()
                .enumerate()
                .map(|(i, &s)| (i as f32 / denom, center_y - sample(s) * amp_scale)),
            rgb(color).into(),
            1.6,
            window,
        );
        return;
    }
    let mut mins = Vec::with_capacity(columns);
    let mut maxs = Vec::with_capacity(columns);
    for col in 0..columns {
        let start = col * frames.len() / columns;
        let end = ((col + 1) * frames.len() / columns).max(start + 1);
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        for &s in &frames[start..end.min(frames.len())] {
            let v = sample(s);
            lo = lo.min(v);
            hi = hi.max(v);
        }
        let x = col as f32 / (columns - 1) as f32;
        mins.push((x, center_y - lo * amp_scale));
        maxs.push((x, center_y - hi * amp_scale));
    }
    let mut poly = PathBuilder::fill();
    poly.move_to(at.origin + point(at.size.width * maxs[0].0, at.size.height * maxs[0].1));
    for &(x, y) in &maxs[1..] {
        poly.line_to(at.origin + point(at.size.width * x, at.size.height * y));
    }
    for &(x, y) in mins.iter().rev() {
        poly.line_to(at.origin + point(at.size.width * x, at.size.height * y));
    }
    poly.close();
    if let Ok(path) = poly.build() {
        window.paint_path(path, alpha(color, 0.35));
    }
    crate::plugin::plot::visuals::trace(at, maxs.into_iter(), rgb(color).into(), 1.2, window);
    crate::plugin::plot::visuals::trace(at, mins.into_iter(), rgb(color).into(), 1.2, window);
}
