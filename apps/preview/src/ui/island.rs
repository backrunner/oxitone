//! Docked panels float as rounded islands on the window background. GPUI clips children to
//! rectangles, so the rim repaints the four corners over canvases that reach the edge.
use crate::ui::{theme::Theme, tokens::radius};
use gpui::{prelude::*, *};
use std::f32::consts::FRAC_PI_2;

/// Space between the outermost islands and the window edge. Dividers fill the other gaps.
pub const GUTTER: f32 = 8.;

impl Theme {
    /// An empty panel. Callers size it, add content and finish with `rim`.
    pub fn island(self) -> Div {
        div()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(radius::XL))
            .bg(rgb(self.panel))
    }

    /// Corner cut-outs and the hairline edge; the last child of an island.
    pub fn rim(self) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            move |at, _, w, _| {
                w.paint_layer(|w| {
                    for corner in 0..4 {
                        if let Some(cut) = cutout(at, radius::XL, corner) {
                            w.paint_path(cut, rgb(self.bg));
                        }
                    }
                    w.paint_quad(
                        outline(at, rgb(self.border), BorderStyle::Solid)
                            .corner_radii(px(radius::XL)),
                    );
                });
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}

/// The area between a square corner and its rounded edge, clockwise from the top left.
fn cutout(at: Bounds<Pixels>, radius: f32, corner: usize) -> Option<Path> {
    let (right, bottom) = (corner == 1 || corner == 2, corner >= 2);
    let tip = point(
        if right { at.right() } else { at.left() },
        if bottom { at.bottom() } else { at.top() },
    );
    let (sx, sy) = (if right { -1. } else { 1. }, if bottom { -1. } else { 1. });
    let center = tip + point(px(radius * sx), px(radius * sy));
    let mut path = PathBuilder::fill();
    path.move_to(tip);
    for step in 0..=8 {
        let a = FRAC_PI_2 * step as f32 / 8.;
        path.line_to(center - point(px(a.sin() * radius * sx), px(a.cos() * radius * sy)));
    }
    path.close();
    path.build().ok()
}
