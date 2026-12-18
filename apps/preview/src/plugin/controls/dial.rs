//! Calibrated dial. The white notch marks the declared reset value. The colored
//! sweep starts at zero for signed parameters and at minimum otherwise.
use super::parameter_drag::Range;
use crate::{app::preview::alpha, plugin::details::ParameterDetail, ui::theme::Theme};
use gpui::{prelude::*, *};

pub fn dial(parameter: &ParameterDetail, theme: Theme) -> impl IntoElement {
    let range = Range::parameter(&parameter.spec);
    let fraction = parameter.fraction();
    let default = range.fraction(parameter.spec.default).clamp(0., 1.) as f32;
    let neutral = if range.min < 0. && range.max > 0. {
        range.fraction(0.) as f32
    } else {
        0.
    };
    canvas(
        |_, _, _| {},
        move |at, _, window, _| {
            let center = at.origin + point(at.size.width / 2., px(30.));
            let position = |value: f32, radius: f32| {
                let angle = (-225. + 270. * value).to_radians();
                center + point(px(angle.cos() * radius), px(angle.sin() * radius))
            };
            let circle = |r: f32, y: f32| {
                Bounds::new(
                    center - point(px(r), px(r - y)),
                    size(px(2. * r), px(2. * r)),
                )
            };
            let gradient = |a, b| {
                linear_gradient(
                    180.,
                    linear_color_stop(rgb(a), 0.),
                    linear_color_stop(rgb(b), 1.),
                )
            };
            let arc = |start: f32, end: f32, radius, width, color: Hsla, window: &mut Window| {
                if (start - end).abs() < 0.002 {
                    return;
                }
                let mut path = PathBuilder::stroke(px(width));
                let samples = ((end - start).abs() * 54.).ceil() as usize;
                path.move_to(position(start, radius));
                for i in 1..=samples {
                    path.line_to(position(
                        start + (end - start) * i as f32 / samples as f32,
                        radius,
                    ));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            };
            window.paint_quad(fill(circle(25., 0.), rgb(theme.inset)).corner_radii(px(25.)));
            // Major marks at quarters, with the reset notch independent of the scale.
            let mut ticks = PathBuilder::stroke(px(1.));
            for tick in 0..=16 {
                let value = tick as f32 / 16.;
                ticks.move_to(position(value, 26.));
                ticks.line_to(position(value, if tick % 4 == 0 { 29. } else { 27.25 }));
            }
            if let Ok(path) = ticks.build() {
                window.paint_path(path, alpha(theme.muted, 0.53));
            }
            let mut mark = PathBuilder::stroke(px(1.7));
            mark.move_to(position(default, 25.8));
            mark.line_to(position(default, 29.6));
            if let Ok(path) = mark.build() {
                window.paint_path(path, rgb(theme.text));
            }
            arc(0., 1., 23., 3., rgb(theme.border_strong).into(), window);
            arc(
                neutral,
                fraction,
                23.,
                2.8,
                rgb(theme.accent).into(),
                window,
            );

            let (rim, edge, face, shade) = if theme.dark {
                (0x626a75, 0x101217, 0x393e48, 0x1e2229)
            } else {
                (0xffffff, 0xa4afbe, 0xffffff, 0xd6dde6)
            };
            window.paint_quad(
                fill(circle(20., 1.6), alpha(0x000000, theme.shadow)).corner_radii(px(20.)),
            );
            window.paint_quad(fill(circle(19.6, 0.), gradient(rim, edge)).corner_radii(px(19.6)));
            window.paint_quad(fill(circle(18.5, 0.), gradient(face, shade)).corner_radii(px(18.5)));
            let mut index = PathBuilder::stroke(px(2.2));
            index.move_to(position(fraction, 5.));
            index.line_to(position(fraction, 18.7));
            if let Ok(path) = index.build() {
                window.paint_path(path, rgb(theme.text));
            }
        },
    )
    .w_full()
    .h(px(58.))
}
