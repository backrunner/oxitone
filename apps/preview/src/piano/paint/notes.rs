use crate::{
    app::preview::alpha,
    document::wire::SourceNote,
    piano::layout::*,
    piano::notes::edit::NoteGesture,
    piano::notes::transform::NoteAction,
    piano::paint::canvas::{Painter, PianoStyle},
    ui::theme::mix,
    ui::tokens::{font, radius},
};
use gpui::*;
use std::collections::BTreeSet;

pub struct PaintedNote {
    pub note: SourceNote,
    pub selected: bool,
}
/// Takes the source notes by value: a frame builds them once and moves them into paint.
pub fn visible_notes(
    source: Vec<SourceNote>,
    selected: &BTreeSet<usize>,
    gesture: Option<&NoteGesture>,
) -> Vec<PaintedNote> {
    let replaced: BTreeSet<_> = gesture
        .into_iter()
        .filter(|g| {
            !matches!(
                g.action,
                NoteAction::Insert
                    | NoteAction::InsertResize
                    | NoteAction::Duplicate
                    | NoteAction::Paint
            )
        })
        .flat_map(|g| g.changes.iter().filter_map(|c| c.index))
        .collect();
    let mut notes: Vec<_> = source
        .into_iter()
        .enumerate()
        .filter_map(|(index, note)| {
            if replaced.contains(&index) {
                return None;
            }
            Some(PaintedNote {
                note,
                selected: selected.contains(&index),
            })
        })
        .collect();
    if let Some(gesture) = gesture.filter(|g| g.action != NoteAction::Erase) {
        notes.extend(gesture.changes.iter().map(|change| PaintedNote {
            note: change.after.clone(),
            selected: gesture.select_after,
        }));
    }
    notes
}
/// Notes use the clip's track color; selection lifts toward the text color so it
/// stays distinct on every track hue. Opacity still encodes velocity.
pub fn note_color(s: PianoStyle, selected: bool) -> u32 {
    if selected {
        mix(s.tint, s.theme.text, 0.55)
    } else {
        s.tint
    }
}

/// Fill opacity for a velocity in 0..=1; zero velocity stays visible and selectable.
pub fn note_opacity(velocity: f64) -> f32 {
    0.22 + velocity.clamp(0., 1.) as f32 * 0.73
}

pub fn paint_notes(
    p: &mut Painter<'_>,
    l: PianoLayout,
    s: PianoStyle,
    notes: &[PaintedNote],
    sounding: &[bool; 128],
    phase: Option<f64>,
) {
    for item in notes {
        let note = &item.note;
        let x = l.x(note.start);
        // Match grid and hit-test endpoints without adding a gap at the note tail.
        let width = (l.x(note.start + note.duration) - x).max(7.);
        let y = l.y(note.pitch);
        if x > KEY_WIDTH + l.grid_width
            || x + width < KEY_WIDTH
            || y > RULER + l.grid_height
            || y + l.key_height < RULER
        {
            continue;
        }
        let active = sounding[usize::from(note.pitch)]
            && phase.is_some_and(|beat| beat >= note.start && beat < note.start + note.duration);
        // One layer per note keeps its body, marks and label in order; later notes still
        // draw above it. The outset covers the sounding glow.
        let area = Bounds::new(
            p.origin + point(px(x), px(y)),
            size(px(width), px(l.key_height)),
        );
        p.layer(area.dilate(px(2.)), |p| {
            paint_note(p, l, s, item, x, y, width, active)
        });
    }
}

/// One note: velocity-weighted body, opaque edge, attack mark at the onset and a
/// label whose ink is chosen against the blended fill rather than the raw tint.
#[allow(clippy::too_many_arguments)]
fn paint_note(
    p: &mut Painter<'_>,
    l: PianoLayout,
    s: PianoStyle,
    item: &PaintedNote,
    x: f32,
    y: f32,
    width: f32,
    active: bool,
) {
    let theme = s.theme;
    let note = &item.note;
    let color = note_color(s, item.selected);
    let opacity = note_opacity(note.velocity);
    let height = (l.key_height - 2.).max(4.);
    let radius = (height * 0.25).clamp(1.5, radius::XS + 1.);
    let top = y + 1.;
    if active {
        p.rounded(
            x - 1.5,
            top - 1.5,
            width + 3.,
            height + 3.,
            radius + 1.5,
            alpha(color, 0.4),
        );
    }
    let edge = if item.selected {
        rgb(theme.text)
    } else if theme.dark {
        rgb(mix(color, 0xffffff, 0.12))
    } else {
        rgb(mix(color, 0x000000, 0.22))
    };
    p.window.paint_quad(quad(
        Bounds::new(
            p.origin + point(px(x), px(top)),
            size(px(width), px(height)),
        ),
        px(radius),
        alpha(color, opacity),
        px(if item.selected { 1.5 } else { 1. }),
        edge,
        BorderStyle::default(),
    ));
    // The onset mark keeps soft (low-velocity) notes crisp where they start.
    if width >= 8. && height >= 6. {
        p.rounded(
            x + 1.,
            top + 1.,
            2.,
            height - 2.,
            1.,
            alpha(if item.selected { theme.text } else { color }, 0.95),
        );
    }
    if height >= 9. && theme.dark {
        p.rect(
            x + radius,
            top + 1.,
            (width - radius * 2.).max(0.),
            1.,
            alpha(0xffffff, 0.08 + opacity * 0.1),
        );
    }
    if width >= 28. && l.key_height >= 12. {
        let row = theme.piano_rows[usize::from(crate::piano::paint::keys::is_black(note.pitch))];
        let fill = mix(row, color, opacity);
        let ink = theme.on_color(fill);
        let size = if l.key_height >= 16. {
            font::CAPTION
        } else {
            font::MICRO
        };
        p.label(x + 6., top, note_name(note.pitch), ink, size, height, false);
    }
    if item.selected && width > 18. && height >= 8. {
        // Resize grip at the tail of a selected note.
        p.rounded(
            x + width - 5.,
            top + 3.,
            2.,
            (height - 6.).max(2.),
            1.,
            alpha(
                theme.on_color(mix(theme.piano_rows[0], color, opacity)),
                0.6,
            ),
        );
    }
}
