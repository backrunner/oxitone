//! Velocity lane: stems share `note_velocity::velocity_at`'s baseline and travel.
use crate::{
    app::preview::alpha,
    piano::layout::*,
    piano::paint::canvas::{Painter, PianoStyle},
    piano::paint::notes::{note_color, PaintedNote},
    ui::tokens::font,
};
use gpui::*;

pub fn paint(
    p: &mut Painter<'_>,
    bounds: Bounds<Pixels>,
    l: PianoLayout,
    s: PianoStyle,
    notes: &[PaintedNote],
    phase: Option<f64>,
) {
    let t = s.theme;
    let top = RULER + l.grid_height;
    let baseline = top + l.velocity_height - 5.;
    let travel = l.velocity_height - 12.;
    p.rect(0., top, l.width, l.velocity_height, rgb(t.panel));
    p.rect(
        KEY_WIDTH,
        top,
        l.grid_width,
        l.velocity_height,
        rgb(t.piano_rows[1]),
    );
    p.rect(0., top, l.width, 1., rgb(t.border_strong));
    p.rect(
        KEY_WIDTH - 1.,
        top,
        1.,
        l.velocity_height,
        rgb(t.border_strong),
    );
    p.label(
        6.,
        baseline - travel * 0.5 - 6.,
        "Velocity",
        t.muted,
        font::CAPTION,
        12.,
        false,
    );
    for (value, label) in [(1., "127"), (0.5, "64"), (0., "0")] {
        p.label(
            KEY_WIDTH - 6.,
            baseline - travel * value - 5.,
            label,
            t.muted,
            font::MICRO,
            10.,
            true,
        );
    }
    let mask = Bounds::new(
        bounds.origin + point(px(KEY_WIDTH), px(top + 1.)),
        size(px(l.grid_width), px(l.velocity_height - 1.)),
    );
    p.window
        .with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            let mut p = Painter {
                origin: bounds.origin,
                window,
                cx: p.cx,
            };
            // Guides, range wash, stems and playhead are all quads: one layer keeps their
            // paint order without a per-quad overlap search.
            p.layer(|p| {
                for value in [0., 0.25, 0.5, 0.75, 1.] {
                    let y = baseline - value * travel;
                    let strength = if value == 0.5 || value == 1. {
                        0.7
                    } else {
                        0.4
                    };
                    p.rect(KEY_WIDTH, y, l.grid_width, 1., alpha(t.border, strength));
                }
                let end = l.x(l.length);
                if end < KEY_WIDTH + l.grid_width {
                    p.out_of_range(
                        end,
                        top,
                        KEY_WIDTH + l.grid_width - end,
                        l.velocity_height,
                        t,
                    );
                    p.rect(end - 0.5, top, 2., l.velocity_height, alpha(t.muted, 0.7));
                }
                for item in notes {
                    let x = l.x(item.note.start);
                    if x < KEY_WIDTH - 7. || x > KEY_WIDTH + l.grid_width {
                        continue;
                    }
                    let color = note_color(s, item.selected);
                    let h = (item.note.velocity as f32 * travel).max(2.);
                    p.rounded(x, baseline - h, 2., h, 1., alpha(color, 0.75));
                    p.rounded(x - 2.5, baseline - h - 3., 7., 7., 3.5, rgb(color));
                    if item.selected {
                        p.rounded(x - 1., baseline - h - 1.5, 4., 4., 2., rgb(t.panel));
                    }
                }
                if let Some(phase) = phase {
                    p.rect(l.x(phase), top, 1.5, l.velocity_height, rgb(t.playhead));
                }
            });
        });
}
