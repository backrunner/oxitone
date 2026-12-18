//! Chart paint primitives; bounded source vectors, with no audio access.
use super::labels::text;
use crate::plugin::plot::dispatch::Diagram;
use crate::{app::preview::alpha, plugin::plot::dispatch::Plot, ui::theme::Theme};
use gpui::*;

pub fn plot(
    plot: &Plot,
    bounds: Bounds<Pixels>,
    theme: Theme,
    right: f32,
    output: Option<&crate::engine::output_spectrum::Curve>,
    window: &mut Window,
    cx: &mut App,
) {
    let at = Bounds::new(
        bounds.origin + point(px(40.), px(18.)),
        size(
            (bounds.size.width - px(40. + right)).max(px(1.)),
            (bounds.size.height - px(48.)).max(px(1.)),
        ),
    );
    let at = if plot.diagram == Diagram::Stereo {
        super::diagram::field(at, theme, window)
    } else {
        at
    };
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        let label_gap = if let Some(keyboard) = &plot.keyboard {
            super::keyboard::scale(keyboard, at, theme, window);
            15.
        } else {
            10.
        };
        for (x, label) in &plot.x {
            let position = at.origin + point(at.size.width * *x, px(0.));
            window.paint_quad(fill(
                Bounds::new(position, size(px(1.), at.size.height)),
                alpha(theme.border, 0.4),
            ));
            text(
                label,
                position + point(px(0.), at.size.height + px(label_gap)),
                theme.muted,
                Some(bounds),
                window,
                cx,
            );
        }
        if let Some(limit) = plot.frequency_limit.filter(|_| at.size.width >= px(570.)) {
            for (hz, label) in [
                (50., "50"),
                (200., "200"),
                (500., "500"),
                (2000., "2k"),
                (5000., "5k"),
            ] {
                if hz * 1.65 >= limit {
                    continue;
                }
                let x = (hz / 20f32).ln() / (limit / 20.).ln();
                text(
                    label,
                    at.origin + point(at.size.width * x, at.size.height + px(label_gap)),
                    theme.muted,
                    Some(bounds),
                    window,
                    cx,
                );
            }
        }
        for (y, label) in &plot.y {
            let position = at.origin + point(px(0.), at.size.height * *y);
            window.paint_quad(fill(
                Bounds::new(position, size(at.size.width, px(1.))),
                alpha(theme.border, 0.4),
            ));
            text(
                label,
                position - point(px(33.), px(6.)),
                theme.muted,
                None,
                window,
                cx,
            );
        }
        if plot.diagram == Diagram::GainStep {
            super::compressor::step(plot, at, theme, window, cx);
        }
        if let Some(output) = output {
            super::monitor::paint(output, at, theme, window, cx);
        }
        window.with_content_mask(Some(ContentMask { bounds: at }), |window| {
            super::diagram::backdrop(plot, at, theme, window);
            super::sample::paint(plot, at, theme, window);
            if let Diagram::Transfer { knee } = plot.diagram {
                super::compressor::transfer(plot, knee, at, theme, window);
                return;
            }
            if let Diagram::Decay { start } = plot.diagram {
                super::decay::paint(plot, start, at, theme, window);
                return;
            }
            if plot.diagram == Diagram::Echoes {
                return;
            }
            for region in &plot.regions {
                let [x, y, w, h] = region.rect;
                let area = Bounds::new(
                    at.origin + point(at.size.width * x, at.size.height * y),
                    size(at.size.width * w, at.size.height * h),
                );
                super::diagram::region(
                    plot.diagram,
                    area,
                    if plot.keyboard.is_some() {
                        super::keyboard::tint(theme, region.color)
                    } else {
                        theme.track(region.color)
                    },
                    window,
                );
                super::labels::region(
                    &region.label,
                    theme.text,
                    at,
                    area,
                    &plot.handles,
                    window,
                    cx,
                );
            }
            for trace in &plot.traces {
                let color = theme.track(trace.color);
                if (trace.points.len() > 8 || trace.points.len() == 5 && plot.handles.len() == 4)
                    && trace.points.windows(2).all(|p| p[1].0 >= p[0].0)
                {
                    area(
                        at,
                        &trace.points,
                        plot.baseline,
                        alpha(
                            color,
                            match (plot.diagram, trace.color) {
                                (Diagram::Equalizer, 0) => 0.09,
                                (Diagram::Equalizer, _) => 0.37,
                                (_, 0) => 0.16,
                                _ => 0.10,
                            },
                        )
                        .into(),
                        window,
                    );
                }
                let primary = trace.color == 0;
                if plot.diagram == Diagram::Stereo {
                    let mut form = PathBuilder::fill();
                    for (i, &(x, y)) in trace.points.iter().enumerate() {
                        let p = at.origin + point(at.size.width * x, at.size.height * y);
                        if i == 0 {
                            form.move_to(p);
                        } else {
                            form.line_to(p);
                        }
                    }
                    form.close();
                    if let Ok(form) = form.build() {
                        window.paint_path(form, alpha(color, 0.08));
                    }
                }
                if primary {
                    crate::plugin::plot::visuals::trace(
                        at,
                        trace.points.iter().copied(),
                        alpha(color, 0.12).into(),
                        6.,
                        window,
                    );
                }
                crate::plugin::plot::visuals::trace(
                    at,
                    trace.points.iter().copied(),
                    alpha(color, if primary { 1. } else { 0.75 }).into(),
                    if primary { 2.2 } else { 1.3 },
                    window,
                );
            }
        });
    });
}

pub fn area(
    at: Bounds<Pixels>,
    points: &[(f32, f32)],
    baseline: f32,
    color: Hsla,
    window: &mut Window,
) {
    let Some(first) = points.first() else {
        return;
    };
    let Some(last) = points.last() else {
        return;
    };
    let position = |x, y| at.origin + point(at.size.width * x, at.size.height * y);
    let mut path = PathBuilder::fill();
    path.move_to(position(first.0, baseline));
    for &(x, y) in points {
        path.line_to(position(x, y));
    }
    path.line_to(position(last.0, baseline));
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
