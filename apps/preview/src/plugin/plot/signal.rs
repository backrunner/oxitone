//! Display paths for measured signals. Keep extrema and use the same contour for fill and stroke.
use gpui::*;

/// Slope in units per sample for a monotone cubic on a uniform grid.
pub(crate) fn tangent(left: f32, right: f32) -> f32 {
    if left * right <= 0. {
        0.
    } else {
        2. * left * right / (left + right)
    }
}

pub(crate) fn stroke(width: f32) -> PathBuilder {
    PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_join: LineJoin::Round,
        ..Default::default()
    }))
}

/// A run of equally spaced measurements. Supply separate runs on either side of a gap.
pub(crate) fn series(
    at: Bounds<Pixels>,
    samples: &[(f32, f32)],
    color: impl Into<Background>,
    width: f32,
    shade: Option<Background>,
    window: &mut Window,
) {
    let [first, second, ..] = samples else { return };
    let pos = |(x, y)| at.origin + point(at.size.width * x, at.size.height * y);
    let mut line = stroke(width);
    line.move_to(pos(*first));
    let mut area = shade.map(|color| {
        let mut path = PathBuilder::fill();
        path.move_to(pos((first.0, 1.)));
        path.line_to(pos(*first));
        (path, color)
    });
    // Subpixel horizontal spans cannot resolve extra curvature.
    let curved = at.size.width * (second.0 - first.0) * window.scale_factor() >= px(2.);
    let mut slope = second.1 - first.1;
    for (i, pair) in samples.windows(2).enumerate() {
        let [(x, y), (u, v)] = [pair[0], pair[1]];
        let delta = v - y;
        let next = samples
            .get(i + 2)
            .map_or(delta, |p| tangent(delta, p.1 - v));
        let end = pos((u, v));
        let append = |path: &mut PathBuilder| {
            if curved {
                let dx = (u - x) / 3.;
                path.cubic_bezier_to(
                    end,
                    pos((x + dx, y + slope / 3.)),
                    pos((u - dx, v - next / 3.)),
                );
            } else {
                path.line_to(end);
            }
        };
        append(&mut line);
        if let Some((path, _)) = &mut area {
            append(path);
        }
        slope = next;
    }
    if let Some((mut path, color)) = area {
        path.line_to(pos((samples[samples.len() - 1].0, 1.)));
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
    if let Ok(path) = line.build() {
        window.paint_path(path, color);
    }
}
