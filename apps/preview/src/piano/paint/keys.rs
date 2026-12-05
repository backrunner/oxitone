//! Keyboard column: white keys keep piano proportions over uniform semitone rows,
//! black keys are short and rounded, and C keys carry octave labels.
use crate::{
    app::preview::alpha,
    piano::layout::*,
    piano::paint::canvas::{Painter, PianoStyle},
    ui::theme::mix,
};
use gpui::*;

const BLACK: [bool; 12] = [
    false, true, false, true, false, false, true, false, true, false, true, false,
];

pub fn is_black(pitch: u8) -> bool {
    BLACK[usize::from(pitch % 12)]
}

/// Black keys span this fraction of the keyboard column.
pub const BLACK_KEY: f32 = 0.6;

/// Vertical extent of a white key: its own row plus half of each adjacent black row.
pub fn white_extent(pitch: u8, y: f32, row: f32) -> (f32, f32) {
    let top = if pitch < 127 && is_black(pitch + 1) {
        y - row * 0.5
    } else {
        y
    };
    let bottom = if pitch > 0 && is_black(pitch - 1) {
        y + row * 1.5
    } else {
        y + row
    };
    (top, bottom)
}

pub fn paint(p: &mut Painter<'_>, l: PianoLayout, s: PianoStyle, sounding: &[bool; 128]) {
    let t = s.theme;
    let black_width = (KEY_WIDTH * BLACK_KEY).round();
    let separator = mix(t.keys[0], 0x000000, 0.2);
    let visible: Vec<u8> = l.visible_keys().collect();
    p.rect(0., RULER, KEY_WIDTH, l.grid_height, rgb(t.keys[0]));
    for &pitch in visible.iter().filter(|&&p| !is_black(p)) {
        let (top, bottom) = white_extent(pitch, l.y(pitch), l.key_height);
        let color = if sounding[usize::from(pitch)] {
            Some(rgb(t.accent))
        } else if s.hover == Some(pitch) {
            Some(rgb(mix(t.keys[0], s.tint, 0.28)))
        } else {
            None
        };
        if let Some(color) = color {
            p.rect(0., top, KEY_WIDTH - 1., bottom - top, color);
        }
    }
    for &pitch in &visible {
        let y = l.y(pitch);
        match pitch % 12 {
            // B|C and E|F share a full-width boundary.
            0 | 5 => p.rect(0., y + l.key_height - 1., KEY_WIDTH, 1., rgb(separator)),
            // Other white keys meet behind the middle of a black key.
            n if BLACK[usize::from(n)] => p.rect(
                black_width,
                y + l.key_height * 0.5 - 0.5,
                KEY_WIDTH - black_width,
                1.,
                rgb(separator),
            ),
            _ => {}
        }
    }
    for &pitch in visible.iter().filter(|&&p| is_black(p)) {
        let y = l.y(pitch);
        let color = if sounding[usize::from(pitch)] {
            t.accent
        } else if s.hover == Some(pitch) {
            mix(t.keys[1], s.tint, 0.45)
        } else {
            t.keys[1]
        };
        p.rounded(
            -3.,
            y + 0.5,
            black_width + 3.,
            l.key_height - 1.,
            2.5,
            rgb(color),
        );
        // A soft top sheen keeps black keys from reading as flat holes.
        p.rect(
            0.,
            y + 1.,
            black_width - 3.,
            1.,
            alpha(0xffffff, if t.dark { 0.10 } else { 0.14 }),
        );
    }
    if l.key_height >= 8. {
        for &pitch in &visible {
            let on = sounding[usize::from(pitch)];
            if pitch % 12 != 0 && !on {
                continue;
            }
            let black = is_black(pitch);
            let color = if on {
                t.on_accent
            } else {
                t.key_text[usize::from(black)]
            };
            let right = if black {
                black_width - 4.
            } else {
                KEY_WIDTH - 6.
            };
            let size = (l.key_height - 3.).clamp(7., 10.5);
            p.label(
                right,
                l.y(pitch),
                note_name(pitch),
                color,
                size,
                l.key_height,
                true,
            );
        }
    }
    p.rect(
        KEY_WIDTH - 1.,
        RULER,
        1.,
        l.grid_height,
        rgb(t.border_strong),
    );
}

#[cfg(test)]
mod tests {
    use super::{is_black, white_extent};

    #[test]
    fn white_keys_extend_under_neighbouring_black_keys() {
        // C (60) sits below C# and has B (59) beneath it: half a row above only.
        assert_eq!(white_extent(60, 100., 10.), (95., 110.));
        // D (62) is flanked by C# and D#.
        assert_eq!(white_extent(62, 100., 10.), (95., 115.));
        // E (64) has F above (white) and D# below.
        assert_eq!(white_extent(64, 100., 10.), (100., 115.));
        // G9 is the top key; F#9 sits beneath it.
        assert_eq!(white_extent(127, 0., 10.), (0., 15.));
        assert_eq!(white_extent(0, 0., 10.), (-5., 10.));
    }

    #[test]
    fn twelve_tone_pattern_has_five_black_keys_per_octave() {
        assert_eq!((0..12).filter(|&p| is_black(p)).count(), 5);
        assert!(is_black(61) && !is_black(60) && !is_black(64) && !is_black(65));
    }
}
