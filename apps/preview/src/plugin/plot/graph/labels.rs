//! Screen-space placement for tick and region captions. Keep live drag targets clear.
use super::handle::{Handle, RADIUS};
use gpui::*;

pub(super) fn shape(label: &str, color: u32, window: &Window) -> ShapedLine {
    let run = TextRun {
        len: label.len(),
        font: font(crate::ui::theme::UI_FONT),
        color: rgb(color).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window.text_system().shape_line(
        label.to_owned().into(),
        px(crate::ui::tokens::font::CAPTION),
        &[run],
        None,
    )
}

pub(crate) fn text(
    label: &str,
    mut at: Point<Pixels>,
    color: u32,
    centered: Option<Bounds<Pixels>>,
    window: &mut Window,
    cx: &mut App,
) {
    let line = shape(label, color, window);
    if let Some(bounds) = centered {
        at.x = (at.x - line.width / 2.).clamp(
            bounds.left() + px(4.),
            (bounds.right() - line.width - px(4.)).max(bounds.left() + px(4.)),
        );
    }
    let _ = line.paint(at, px(12.), gpui::TextAlign::Left, None, window, cx);
}

pub(super) fn region(
    name: &str,
    color: u32,
    chart: Bounds<Pixels>,
    area: Bounds<Pixels>,
    handles: &[Handle],
    window: &mut Window,
    cx: &mut App,
) {
    if name.is_empty() || area.size.height <= px(17.) || area.size.width <= px(32.) {
        return;
    }
    let line = shape(name, color, window);
    if let Some(at) = placement(line.width, chart, area, handles) {
        let _ = line.paint(at, px(12.), gpui::TextAlign::Left, None, window, cx);
    } else if handles.is_empty() && area.size.height >= px(40.) {
        if let Some((label, key)) = name.split_once(' ') {
            for (index, word) in [label, key].into_iter().enumerate() {
                let line = shape(word, color, window);
                if line.width + px(4.) <= area.size.width {
                    let at = point(
                        area.center().x - line.width / 2.,
                        area.top() + px(8. + index as f32 * 13.),
                    );
                    let _ = line.paint(at, px(12.), gpui::TextAlign::Left, None, window, cx);
                }
            }
        }
    }
}

fn placement(
    width: Pixels,
    chart: Bounds<Pixels>,
    area: Bounds<Pixels>,
    handles: &[Handle],
) -> Option<Point<Pixels>> {
    if width + px(8.) > area.size.width {
        return None;
    }
    let top = (area.top() + px(8.)).min(area.bottom() - px(14.));
    let left = area.left() + px(6.).min((area.size.width - width) / 2.);
    if handles.is_empty() {
        return Some(point(left, top));
    }
    let center = area.left() + (area.size.width - width) / 2.;
    let bottom = (area.bottom() - px(20.)).max(area.top() + px(2.));
    [
        point(center, top),
        point(center, bottom),
        point(left, top),
        point(left, bottom),
    ]
    .into_iter()
    .find(|at| {
        handles.iter().all(|h| {
            let x = chart.left() + chart.size.width * h.position.0.clamp(0., 1.);
            let y = chart.top() + chart.size.height * h.position.1.clamp(0., 1.);
            let gap = px(RADIUS + 3.);
            x + gap <= at.x
                || x - gap >= at.x + width
                || y + gap <= at.y
                || y - gap >= at.y + px(12.)
        })
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/plugin/plot/graph/labels.rs"]
mod tests;
