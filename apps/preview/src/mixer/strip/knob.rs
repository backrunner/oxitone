//! Compact value-arc knob paint shared by strip pan and insert wet/dry. Input and source
//! transactions belong to the wrapping control.
use crate::ui::theme::Theme;
use gpui::{prelude::*, *};

/// Knob face for `fraction` in 0..=1 over a 270° sweep. Bipolar arcs grow from 12 o'clock.
pub fn knob(fraction: f32, bipolar: bool, color: Rgba, theme: Theme, diameter: f32) -> Canvas<()> {
    let fraction = fraction.clamp(0., 1.);
    canvas(
        |_, _, _| {},
        move |at, _, window, _| {
            let scale = diameter / 24.;
            let center = at.origin + point(px(diameter / 2.), px(diameter / 2.));
            let angle = |fraction: f32| -225. + 270. * fraction;
            let arc = |from: f32, to: f32, radius: f32, width: f32| {
                let mut path = PathBuilder::stroke(px(width));
                let steps = (((to - from).abs() / 8.).ceil() as usize).max(1);
                for i in 0..=steps {
                    let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
                    let p = center + point(px(a.cos() * radius), px(a.sin() * radius));
                    if i == 0 {
                        path.move_to(p);
                    } else {
                        path.line_to(p);
                    }
                }
                path.build().ok()
            };
            let (radius, stroke) = (10. * scale, 2.5 * scale);
            if let Some(path) = arc(-225., 45., radius, stroke) {
                window.paint_path(path, rgb(theme.border_strong));
            }
            let start = if bipolar { 0.5 } else { 0. };
            if (fraction - start).abs() > 0.0025 {
                if let Some(path) = arc(angle(start), angle(fraction), radius, stroke) {
                    window.paint_path(path, color);
                }
            }
            let cap = 6.5 * scale;
            window.paint_quad(
                fill(
                    Bounds::new(
                        center - point(px(cap), px(cap)),
                        size(px(cap * 2.), px(cap * 2.)),
                    ),
                    rgb(theme.raised),
                )
                .corner_radii(px(cap))
                .border_widths(px(1.))
                .border_color(rgb(theme.border_strong)),
            );
            let radians = angle(fraction).to_radians();
            let mut needle = PathBuilder::stroke(px(1.75 * scale));
            let (inner, outer) = (1.5 * scale, 6. * scale);
            needle.move_to(center + point(px(radians.cos() * inner), px(radians.sin() * inner)));
            needle.line_to(center + point(px(radians.cos() * outer), px(radians.sin() * outer)));
            if let Ok(path) = needle.build() {
                window.paint_path(path, rgb(theme.text));
            }
        },
    )
    .size(px(diameter))
}
