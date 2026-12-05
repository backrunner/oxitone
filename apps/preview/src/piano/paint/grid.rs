//! Piano note grid and local Pattern ruler, shaded by bar and by the Pattern's own length.
use crate::{
    app::preview::alpha,
    piano::layout::*,
    piano::paint::canvas::{Painter, PianoStyle},
    piano::paint::keys::is_black,
    ui::tokens::font,
};
use gpui::*;

/// Beats of the visible horizontal range, padded so partial cells still paint.
fn visible_beats(l: PianoLayout) -> (f64, f64) {
    (l.beat(KEY_WIDTH), l.beat(KEY_WIDTH + l.grid_width) + 1.)
}

pub fn rows_and_columns(p: &mut Painter<'_>, l: PianoLayout, s: PianoStyle, snap: Snap) {
    let t = s.theme;
    for pitch in l.visible_keys() {
        let y = l.y(pitch);
        p.rect(
            KEY_WIDTH,
            y,
            l.grid_width,
            l.key_height,
            rgb(t.piano_rows[usize::from(is_black(pitch))]),
        );
        if s.hover == Some(pitch) {
            p.rect(
                KEY_WIDTH,
                y,
                l.grid_width,
                l.key_height,
                alpha(s.tint, 0.08),
            );
        }
        // White-to-white neighbours (B|C, E|F) need an explicit boundary.
        match pitch % 12 {
            0 => p.rect(
                KEY_WIDTH,
                y + l.key_height - 1.,
                l.grid_width,
                1.,
                alpha(t.border_strong, 0.9),
            ),
            5 => p.rect(
                KEY_WIDTH,
                y + l.key_height - 1.,
                l.grid_width,
                1.,
                alpha(t.border, 0.7),
            ),
            _ => {}
        }
    }
    let (first, last) = visible_beats(l);
    let bar = s.bar_beats.max(0.25);
    let first_bar = (first / bar).floor() as i64;
    let last_bar = (last / bar).ceil() as i64;
    for index in first_bar..=last_bar {
        if index.rem_euclid(2) == 1 {
            let x = l.x(index as f64 * bar);
            p.rect(
                x,
                RULER,
                bar as f32 * l.beat_width,
                l.grid_height,
                alpha(t.text, if t.dark { 0.018 } else { 0.022 }),
            );
        }
    }
    let step = l.grid_step().max(snap.step());
    let first_tick = (first / step).floor() as i64;
    let last_tick = (last / step).ceil() as i64;
    for tick in first_tick.max(0)..=last_tick {
        let beat = tick as f64 * step;
        let on_bar = (beat / bar - (beat / bar).round()).abs() < 1e-6;
        let color = if on_bar {
            alpha(t.border_strong, 1.)
        } else if beat.fract() == 0. {
            alpha(t.border, 0.95)
        } else {
            alpha(t.border, 0.45)
        };
        p.rect(l.x(beat), RULER, 1., l.grid_height, color);
    }
    let end = l.x(l.length);
    if end < KEY_WIDTH + l.grid_width {
        // Beats past the Pattern length stay editable; drawing there extends the Pattern.
        p.out_of_range(end, RULER, KEY_WIDTH + l.grid_width - end, l.grid_height, t);
        p.rect(end - 0.5, RULER, 2., l.grid_height, alpha(t.muted, 0.7));
    }
}

pub fn ruler(
    p: &mut Painter<'_>,
    bounds: Bounds<Pixels>,
    l: PianoLayout,
    s: PianoStyle,
    phase: Option<f64>,
) {
    let t = s.theme;
    p.rect(0., 0., l.width, RULER, rgb(t.panel));
    p.rect(0., RULER - 1., l.width, 1., rgb(t.border));
    p.rect(KEY_WIDTH - 1., 0., 1., RULER, rgb(t.border));
    let mask = Bounds::new(
        bounds.origin + point(px(KEY_WIDTH), px(0.)),
        size(px(l.grid_width), px(RULER)),
    );
    p.window
        .with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            let mut p = Painter {
                origin: bounds.origin,
                window,
                cx: p.cx,
            };
            let (first, last) = visible_beats(l);
            let bar = s.bar_beats.max(0.25);
            let bar_width = bar as f32 * l.beat_width;
            let mut stride = 1_i64;
            while bar_width * (stride as f32) < 36. && stride < 1 << 12 {
                stride *= 2;
            }
            let beat_labels = l.beat_width >= 44.;
            for index in ((first / bar).floor() as i64).max(0)..=(last / bar).ceil() as i64 {
                let start = index as f64 * bar;
                let x = l.x(start);
                let labeled = index % stride == 0;
                p.rect(
                    x,
                    if labeled { 0. } else { RULER - 9. },
                    1.,
                    if labeled { RULER } else { 9. },
                    alpha(t.border_strong, 1.),
                );
                if labeled {
                    let color = if start < l.length { t.text } else { t.muted };
                    p.label(
                        x + 5.,
                        1.,
                        (index + 1).to_string(),
                        color,
                        font::SMALL,
                        16.,
                        false,
                    );
                }
                if l.beat_width >= 12. {
                    let mut beat = 1.;
                    while beat < bar - 1e-9 {
                        let bx = l.x(start + beat);
                        p.rect(bx, RULER - 6., 1., 6., alpha(t.border_strong, 0.8));
                        if beat_labels {
                            let text = format!("{}.{}", index + 1, beat as i64 + 1);
                            p.label(bx + 4., 3., text, t.faint, font::MICRO, 14., false);
                        }
                        beat += 1.;
                    }
                }
            }
            let end = l.x(l.length);
            if end < KEY_WIDTH + l.grid_width {
                p.out_of_range(end, 0., KEY_WIDTH + l.grid_width - end, RULER - 1., t);
                p.rect(end - 0.5, 0., 2., RULER - 1., rgb(t.muted));
            }
            if let Some(phase) = phase {
                crate::playlist::ruler::triangle(
                    p.window,
                    bounds.origin + point(px(l.x(phase) + 0.75), px(RULER - 9.)),
                    5.,
                    8.,
                    rgb(t.playhead),
                );
            }
        });
}
