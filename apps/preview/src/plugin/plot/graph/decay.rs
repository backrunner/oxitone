//! Loss contours of the eight-loop nominal response. A point on the outer
//! boundary is 60 dB down. Attenuation in dB is linear in elapsed time.
use crate::{
    app::preview::alpha,
    plugin::plot::{dispatch::Plot, visuals::trace},
    ui::theme::{mix, Theme},
};
use gpui::*;

pub(super) fn paint(plot: &Plot, start: f32, at: Bounds<Pixels>, t: Theme, w: &mut Window) {
    let [boundary, target] = plot.traces.as_slice() else {
        return;
    };
    let point_at = |x: f32, y: f32| at.origin + point(at.size.width * x, at.size.height * y);
    let stop = t.track(target.color);
    let low = t.track(boundary.color);
    let layers = 24;
    for i in (1..=layers).rev() {
        let d = i as f32 / layers as f32;
        let level = boundary
            .points
            .iter()
            .map(|&(x, y)| (start + (x - start) * d, y));
        let mut path = PathBuilder::fill();
        path.move_to(point_at(start, 1.));
        for (x, y) in level.clone() {
            path.line_to(point_at(x, y));
        }
        path.line_to(point_at(start, 0.));
        path.close();
        if let Ok(p) = path.build() {
            let intensity = if t.dark { 0.09 } else { 0.06 };
            w.paint_path(
                p,
                linear_gradient(
                    180.,
                    linear_color_stop(alpha(stop, intensity), 0.),
                    linear_color_stop(alpha(low, intensity), 1.),
                ),
            );
        }
        let color = mix(low, t.text, 0.22);
        if i % 4 == 0 {
            trace(
                at,
                level,
                alpha(color, if i == layers { 0.95 } else { 0.42 }).into(),
                if i == layers { 2.2 } else { 0.95 },
                w,
            );
        }
    }
    // Crosshair marks the frequency where the damping loss is specified.
    if let Some(&(x, y)) = target.points.last() {
        let anchor = point_at(x, y);
        let mut guides = PathBuilder::stroke(px(1.));
        for (length, axis) in [
            (anchor.x - at.left(), point(px(-1.), px(0.))),
            (at.bottom() - anchor.y, point(px(0.), px(1.))),
        ] {
            for i in (0..f32::from(length) as i32).step_by(6) {
                guides.move_to(anchor + axis * i as f32);
                guides.line_to(anchor + axis * (i + 3) as f32);
            }
        }
        if let Ok(p) = guides.build() {
            w.paint_path(p, alpha(t.text, 0.68));
        }
        w.paint_quad(quad(
            Bounds::new(anchor - point(px(5.), px(5.)), size(px(10.), px(10.))),
            px(5.),
            rgb(stop),
            px(1.5),
            rgb(t.text),
            BorderStyle::default(),
        ));
    }
}
