//! Calibrated dial. The white notch marks the declared reset value. The colored
//! sweep starts at zero for signed parameters and at minimum otherwise.
use super::parameter_drag::Range;
use crate::{
    app::preview::alpha,
    plugin::{
        details::ParameterDetail,
        skin::cap::{sweep, Cap},
    },
    ui::theme::{mix, Theme},
};
use gpui::{prelude::*, *};

/// Dials of a device with only a few parameters.
pub const LARGE: f32 = 1.64;
const CENTER: f32 = 30.;
const TRACK: f32 = 23.;
const CAP: f32 = 17.5;

pub fn dial(parameter: &ParameterDetail, theme: Theme, cap: Cap, scale: f32) -> impl IntoElement {
    let range = Range::parameter(&parameter.spec);
    let fraction = parameter.fraction();
    let default = range.fraction(parameter.spec.default).clamp(0., 1.) as f32;
    let neutral = if range.min < 0. && range.max > 0. {
        range.fraction(0.) as f32
    } else {
        0.
    };
    let lit = if parameter.automation.is_empty() {
        theme.accent
    } else {
        theme.gold
    };
    canvas(
        |_, _, _| {},
        move |at, _, window, _| {
            let (track, body) = (TRACK * scale, CAP * scale);
            let center = at.origin + point(at.size.width / 2., px(CENTER * scale));
            let position = |value: f32, radius: f32| {
                let angle = sweep(value);
                center + point(px(angle.cos() * radius), px(angle.sin() * radius))
            };
            let mut ticks = PathBuilder::stroke(px(1.));
            for tick in 0..=8 {
                let value = tick as f32 / 8.;
                ticks.move_to(position(value, track + 3.2 * scale));
                ticks.line_to(position(
                    value,
                    track + if tick % 4 == 0 { 6. } else { 4.6 } * scale,
                ));
            }
            if let Ok(path) = ticks.build() {
                window.paint_path(path, alpha(theme.muted, 0.5));
            }
            let arc = |start: f32, end: f32, width: f32, color: Rgba, window: &mut Window| {
                if (start - end).abs() < 0.002 {
                    return;
                }
                let mut path = PathBuilder::stroke(px(width));
                let samples = ((end - start).abs() * 54. * scale).ceil() as usize;
                path.move_to(position(start, track));
                for i in 1..=samples {
                    let value = start + (end - start) * i as f32 / samples as f32;
                    path.line_to(position(value, track));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            };
            // A dark groove with a lit filament reads as a light ring on every finish.
            let groove = if theme.dark {
                mix(theme.panel, 0x000000, 0.62)
            } else {
                mix(theme.panel, 0x101828, 0.24)
            };
            arc(0., 1., 4. * scale, rgb(groove), window);
            if theme.dark {
                arc(neutral, fraction, 8.5 * scale, alpha(lit, 0.13), window);
            }
            arc(neutral, fraction, 2.6 * scale, rgb(lit), window);
            let mut mark = PathBuilder::stroke(px(1.6));
            mark.move_to(position(default, track + 2.6 * scale));
            mark.line_to(position(default, track + 6.6 * scale));
            if let Ok(path) = mark.build() {
                window.paint_path(path, rgb(theme.text));
            }
            cap.paint(center, body, sweep(fraction), lit, window);
        },
    )
    .w_full()
    .h(px(58. * scale))
}
