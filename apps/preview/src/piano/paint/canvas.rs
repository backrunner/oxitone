//! Piano rendering is clipped to the viewport; keys/ruler/velocity stay pinned.
//! Layers: grid, notes and playhead; keyboard; ruler; velocity lane; scrollbars.
use crate::{app::preview::alpha, piano::layout::*, ui::theme::Theme, ui::tokens::font};
use gpui::*;

/// Colors and musical context shared by all piano layers.
#[derive(Clone, Copy)]
pub struct PianoStyle {
    pub theme: Theme,
    /// Track color of the edited clip; notes and velocity stems use it.
    pub tint: u32,
    /// Quarter-note beats per bar at the clip start.
    pub bar_beats: f64,
    /// Pitch row under the pointer.
    pub hover: Option<u8>,
    /// Whether gestures can write notes; selects the empty-Pattern hint.
    pub editable: bool,
}

pub(crate) struct Painter<'a> {
    pub origin: Point<Pixels>,
    pub window: &'a mut Window,
    pub cx: &'a mut App,
}
impl Painter<'_> {
    /// Paints `f` inside one GPUI layer: its primitives share a draw order (quads in paint
    /// order, then text) instead of each searching earlier overlaps.
    pub fn layer(&mut self, f: impl FnOnce(&mut Painter<'_>)) {
        let origin = self.origin;
        let cx = &mut *self.cx;
        self.window
            .paint_layer(|window| f(&mut Painter { origin, window, cx }));
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
        if w > 0. && h > 0. {
            self.window.paint_quad(fill(
                Bounds::new(self.origin + point(px(x), px(y)), size(px(w), px(h))),
                color,
            ));
        }
    }
    pub fn rounded(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Rgba) {
        if w > 0. && h > 0. {
            self.window.paint_quad(
                fill(
                    Bounds::new(self.origin + point(px(x), px(y)), size(px(w), px(h))),
                    color,
                )
                .corner_radii(px(radius.min(w * 0.5).min(h * 0.5))),
            );
        }
    }
    /// Time past the edited range: a dimming wash plus a hatch, shared with the Playlist.
    pub fn out_of_range(&mut self, x: f32, y: f32, w: f32, h: f32, theme: Theme) {
        if w > 0. && h > 0. {
            let area = Bounds::new(self.origin + point(px(x), px(y)), size(px(w), px(h)));
            self.window.paint_quad(fill(area, theme.out_of_range()));
            self.window.paint_quad(fill(area, theme.hatch()));
        }
    }
    /// Label with explicit font size; `right` aligns its trailing edge to `x`.
    #[allow(clippy::too_many_arguments)]
    pub fn label(
        &mut self,
        x: f32,
        y: f32,
        label: impl Into<SharedString>,
        color: u32,
        font_size: f32,
        height: f32,
        right: bool,
    ) {
        let label = label.into();
        let run = TextRun {
            len: label.len(),
            font: crate::ui::theme::numeric_font(FontWeight::MEDIUM),
            color: rgb(color).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = self
            .window
            .text_system()
            .shape_line(label, px(font_size), &[run], None);
        let x = if right { x - f32::from(line.width) } else { x };
        self.paint_line(line, x, y, height);
    }
    /// Label horizontally centered on `x`, for canvas hints and empty states.
    pub fn centered(&mut self, x: f32, y: f32, label: &'static str, color: u32, font_size: f32) {
        let run = TextRun {
            len: label.len(),
            font: crate::ui::theme::numeric_font(FontWeight::MEDIUM),
            color: rgb(color).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = self
            .window
            .text_system()
            .shape_line(label.into(), px(font_size), &[run], None);
        let x = x - f32::from(line.width) * 0.5;
        self.paint_line(line, x, y, font_size + 6.);
    }
    fn paint_line(&mut self, line: ShapedLine, x: f32, y: f32, height: f32) {
        let start = self.origin + point(px(x), px(y));
        let label = Bounds::new(start, size(line.width, px(height)));
        if !fits(self.window.content_mask().bounds, label) {
            return;
        }
        let _ = line.paint(
            start,
            px(height),
            TextAlign::Left,
            None,
            self.window,
            self.cx,
        );
    }
}

/// A clipped pitch name or beat number can read as a different value.
fn fits(mask: Bounds<Pixels>, label: Bounds<Pixels>) -> bool {
    mask.left() <= label.left()
        && mask.top() <= label.top()
        && mask.right() >= label.right()
        && mask.bottom() >= label.bottom()
}

#[cfg(test)]
#[path = "../../../tests/unit/piano/paint/canvas.rs"]
mod tests;

#[allow(clippy::too_many_arguments)]
pub fn paint(
    bounds: Bounds<Pixels>,
    l: PianoLayout,
    style: PianoStyle,
    notes: &[crate::piano::paint::notes::PaintedNote],
    sounding: &[bool; 128],
    phase: Option<f64>,
    snap: Snap,
    window: &mut Window,
    cx: &mut App,
) {
    let theme = style.theme;
    let grid = Bounds::new(
        bounds.origin + point(px(KEY_WIDTH), px(RULER)),
        size(px(l.grid_width), px(l.grid_height)),
    );
    window.with_content_mask(Some(ContentMask { bounds: grid }), |window| {
        let mut p = Painter {
            origin: bounds.origin,
            window,
            cx,
        };
        p.layer(|p| crate::piano::paint::grid::rows_and_columns(p, l, style, snap));
        crate::piano::paint::notes::paint_notes(&mut p, l, style, notes, sounding, phase);
        if notes.is_empty() {
            empty_hint(&mut p, l, style);
        }
        if let Some(phase) = phase {
            p.rect(l.x(phase), RULER, 1.5, l.grid_height, rgb(theme.playhead));
        }
    });
    let keys = Bounds::new(
        bounds.origin + point(px(0.), px(RULER)),
        size(px(KEY_WIDTH), px(l.grid_height)),
    );
    window.with_content_mask(Some(ContentMask { bounds: keys }), |window| {
        let mut p = Painter {
            origin: bounds.origin,
            window,
            cx,
        };
        crate::piano::paint::keys::paint(&mut p, l, style, sounding);
    });
    let mut p = Painter {
        origin: bounds.origin,
        window,
        cx,
    };
    crate::piano::paint::grid::ruler(&mut p, bounds, l, style, phase);
    crate::piano::paint::velocity::paint(&mut p, bounds, l, style, notes, phase);
    scrollbars(&mut p, l, theme);
}

/// Centered guidance over an empty Pattern, kept inside the visible grid.
fn empty_hint(p: &mut Painter<'_>, l: PianoLayout, s: PianoStyle) {
    let t = s.theme;
    let x = KEY_WIDTH + l.grid_width * 0.5;
    let y = RULER + l.grid_height * 0.5 - 16.;
    p.centered(x, y, "This Pattern has no notes", t.muted, font::SMALL);
    let hint = if s.editable {
        "Click to draw · P draw · B paint · E select"
    } else {
        "Notes written in code appear here"
    };
    p.centered(x, y + 18., hint, t.faint, font::CAPTION);
}

fn scrollbars(p: &mut Painter<'_>, l: PianoLayout, t: Theme) {
    let thumb = alpha(t.muted, 0.55);
    p.rect(
        l.width - SCROLLBAR,
        RULER,
        SCROLLBAR,
        l.grid_height,
        rgb(t.panel),
    );
    let (top, vertical) =
        crate::workspace::state::thumb(l.grid_height, l.grid_height, l.max_y, -l.scroll_y);
    p.rounded(
        l.width - 7.5,
        RULER + top + 1.,
        5.,
        vertical - 2.,
        2.5,
        thumb,
    );
    p.rect(0., l.height - SCROLLBAR, l.width, SCROLLBAR, rgb(t.panel));
    let (left, horizontal) =
        crate::workspace::state::thumb(l.grid_width, l.grid_width, l.max_x, -l.scroll_x);
    p.rounded(
        KEY_WIDTH + left + 1.,
        l.height - 7.5,
        horizontal - 2.,
        5.,
        2.5,
        thumb,
    );
}
