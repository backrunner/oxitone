//! Marker height is the nominal gain on that trip through the delay, before
//! filtering. The small fins are anchored at the actual repetition times.
use crate::{
    app::preview::alpha,
    plugin::plot::{dispatch::Plot, visuals::trace},
    ui::theme::Theme,
};
use gpui::*;

pub(super) fn paint(plot: &Plot, at: Bounds<Pixels>, t: Theme, w: &mut Window) {
    let paired = matches!(plot.traces.as_slice(),[left,right] if left.points==right.points);
    let width = f32::from(at.size.width);
    let foot = (width * if paired { 0.023 } else { 0.045 }).clamp(6., 36.);
    for channel in &plot.traces {
        let color = t.track(channel.color);
        let side = if channel.color == 0 { -1. } else { 1. };
        let direction = if paired { side } else { 1. };
        let shift = if paired { side * 1.8 } else { 0. };
        trace(
            at,
            channel.points.iter().map(|(x, y)| (*x + shift / width, *y)),
            alpha(color, 0.64).into(),
            1.4,
            w,
        );
        for &(x, y) in &channel.points {
            let tip = at.origin + point(at.size.width * x + px(shift), at.size.height * y);
            let height = at.size.height * (1. - y);
            if height < px(0.1) {
                continue;
            }
            // A tapered body makes successive returns visible down to the noise floor.
            let mut path = PathBuilder::fill();
            path.move_to(tip);
            for j in 1..=24 {
                let u = j as f32 / 24.;
                let dx = direction * foot * u;
                path.line_to(tip + point(px(dx), height * (1. - (1. - u).powi(3))));
            }
            path.line_to(tip + point(px(0.), height));
            path.close();
            if let Ok(p) = path.build() {
                w.paint_path(
                    p,
                    linear_gradient(
                        180.,
                        linear_color_stop(alpha(color, 0.66), 0.),
                        linear_color_stop(alpha(color, 0.13), 1.),
                    ),
                );
            }
            w.paint_quad(fill(
                Bounds::new(tip - point(px(1.25), px(0.)), size(px(2.5), height)),
                linear_gradient(
                    180.,
                    linear_color_stop(rgb(color), 0.),
                    linear_color_stop(alpha(color, 0.34), 1.),
                ),
            ));
            let cap = if paired { px(2.) } else { px(4.) };
            w.paint_quad(fill(
                Bounds::new(tip - point(cap, px(1.5)), size(cap * 2., px(3.))),
                rgb(color),
            ));
        }
    }
}
