//! Compact value-arc knob paint shared by strip pan and insert wet/dry. Input and source
//! transactions belong to the wrapping control.
use crate::ui::{
    dial_track::{band, sweep},
    theme::Theme,
};
use gpui::{prelude::*, *};

/// Knob face for `fraction` in 0..=1 over a 270° sweep. Bipolar arcs grow from 12 o'clock.
pub fn knob(fraction: f32, bipolar: bool, color: Rgba, theme: Theme, diameter: f32) -> Canvas<()> {
    let fraction = fraction.clamp(0., 1.);
    canvas(
        |_, _, _| {},
        move |at, _, window, _| {
            let scale = diameter / 24.;
            let center = at.origin + point(px(diameter / 2.), px(diameter / 2.));
            let (radius, stroke) = (10. * scale, 2.5 * scale);
            if let Some(path) = band(center, radius, stroke, 0., 1.) {
                window.paint_path(path, rgb(theme.border_strong));
            }
            let start = if bipolar { 0.5 } else { 0. };
            if (fraction - start).abs() > 0.0025 {
                if let Some(path) = band(center, radius, stroke, start, fraction) {
                    window.paint_path(path, color);
                }
            }
            let radians = sweep(fraction);
            if bipolar {
                let disc = |r: f32| {
                    let d = px(r * scale);
                    Bounds::new(center - point(d, d), size(d * 2., d * 2.))
                };
                let (top, bottom) = if theme.dark {
                    (0x58616c, 0x242932)
                } else {
                    (0xffffff, 0xb5beca)
                };
                window
                    .paint_quad(fill(disc(8.35), rgb(theme.inset)).corner_radii(px(8.35 * scale)));
                window.paint_quad(
                    fill(
                        disc(7.55),
                        linear_gradient(
                            165.,
                            linear_color_stop(rgb(top), 0.),
                            linear_color_stop(rgb(bottom), 1.),
                        ),
                    )
                    .corner_radii(px(7.55 * scale)),
                );
                let polar = |r: f32| {
                    center + point(px(radians.cos() * scale * r), px(radians.sin() * scale * r))
                };
                let mut pointer = PathBuilder::stroke(px(1.8 * scale));
                pointer.move_to(polar(1.3));
                pointer.line_to(polar(7.4));
                if let Ok(p) = pointer.build() {
                    window.paint_path(p, rgb(theme.text));
                }
                window.paint_quad(fill(
                    Bounds::new(
                        center + point(px(-0.65), px(-11.5 * scale)),
                        size(px(1.3), px(3.0 * scale)),
                    ),
                    color,
                ));
                return;
            }
            crate::plugin::skin::cap::Cap::Halo.paint(
                center,
                7.6 * scale,
                radians,
                theme.accent,
                window,
            );
        },
    )
    .size(px(diameter))
}
