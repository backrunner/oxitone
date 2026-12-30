//! Calibrated dial. The white notch marks the declared reset value. The colored
//! sweep starts at zero for signed parameters and at minimum otherwise.
use super::parameter_drag::Range;
use crate::{
    app::preview::alpha,
    plugin::{details::ParameterDetail, skin::cap::Cap},
    ui::{
        dial_track::{band, sweep},
        theme::{mix, Theme},
    },
};
use gpui::{prelude::*, *};

/// Dials of a device with only a few parameters.
pub const LARGE: f32 = 1.64;
const CENTER: f32 = 30.;
const TRACK: f32 = 23.;
const CAP: f32 = 18.;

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
            for tick in 0..=12 {
                let value = tick as f32 / 12.;
                if (value - default).abs() < 0.018 {
                    continue;
                }
                ticks.move_to(position(value, track + 2.6 * scale));
                ticks.line_to(position(
                    value,
                    track + if tick % 3 == 0 { 5.8 } else { 4.3 } * scale,
                ));
            }
            if let Ok(path) = ticks.build() {
                window.paint_path(path, alpha(theme.muted, 0.62));
            }
            let groove = if theme.dark {
                mix(theme.panel, theme.muted, 0.20)
            } else {
                mix(theme.panel, 0x101828, 0.21)
            };
            if let Some(path) = band(center, track, 3.1 * scale, 0., 1.) {
                window.paint_path(path, rgb(groove));
            }
            if (neutral - fraction).abs() >= 0.002 {
                if let Some(path) = band(center, track, 3.1 * scale, neutral, fraction) {
                    window.paint_path(path, rgb(lit));
                }
            }
            let mut mark = PathBuilder::stroke(px(1.6));
            mark.move_to(position(default, track + 2.3 * scale));
            mark.line_to(position(default, track + 6.3 * scale));
            if let Ok(path) = mark.build() {
                window.paint_path(path, rgb(theme.text));
            }
            cap.paint(center, body, sweep(fraction), lit, window);
        },
    )
    .w_full()
    .h(px(58. * scale))
}
