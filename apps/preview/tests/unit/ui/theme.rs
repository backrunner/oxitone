//! Readability checks cover both palettes without coupling tests to exact colors.
use crate::ui::theme::{contrast, mix, Theme};
use gpui::WindowAppearance;

fn readable(foreground: u32, background: u32, minimum: f32) {
    let ratio = contrast(foreground, background);
    assert!(
        ratio >= minimum,
        "{foreground:06x} on {background:06x}: {ratio:.2} < {minimum}"
    );
}

fn themes() -> [Theme; 2] {
    [
        Theme::from_appearance(WindowAppearance::Light),
        Theme::from_appearance(WindowAppearance::Dark),
    ]
}

#[test]
fn text_remains_readable_on_both_system_themes() {
    for t in themes() {
        for surface in [
            t.bg,
            t.panel,
            t.raised,
            t.inset,
            t.selected,
            t.scope,
            t.button,
            t.button_hover,
        ] {
            readable(t.text, surface, 4.5);
            readable(t.muted, surface, 4.5);
        }
        for surface in [t.bg, t.panel, t.selected] {
            readable(t.accent, surface, 4.5);
            readable(t.gold, surface, 4.5);
        }
        readable(t.on_accent, t.accent, 4.5);
        for key in 0..2 {
            readable(t.key_text[key], t.keys[key], 4.5);
        }
        for color in [t.mute, t.solo] {
            readable(t.on_color(color), color, 4.5);
        }
    }
}

#[test]
fn tertiary_text_marks_stay_distinguishable() {
    for t in themes() {
        for surface in [t.bg, t.panel, t.raised, t.lanes[0], t.lanes[1]] {
            readable(t.faint, surface, 3.);
        }
        // Tertiary must stay quieter than secondary text on the main surfaces.
        assert!(contrast(t.faint, t.panel) < contrast(t.muted, t.panel));
    }
}

#[test]
fn note_labels_follow_the_blended_fill() {
    for t in themes() {
        for tint in t.tracks {
            for row in t.piano_rows {
                for velocity in [0., 0.5, 1.] {
                    let opacity = crate::piano::paint::notes::note_opacity(velocity);
                    let fill = mix(row, tint, opacity);
                    readable(t.on_color(fill), fill, 4.5);
                }
            }
        }
    }
}

#[test]
fn clip_headers_and_contents_stay_legible() {
    for t in themes() {
        for tint in t.tracks {
            let header = t.clip_header(tint);
            readable(t.on_color(header), header, 4.5);
            readable(t.clip_title(tint), t.clip_body(tint, false, true), 4.5);
            readable(t.clip_title(tint), t.clip_band(tint), 4.5);
            readable(t.muted, t.clip_body(tint, false, false), 4.5);
            for selected in [false, true] {
                readable(t.clip_content(tint), t.clip_body(tint, selected, true), 3.);
            }
            for lane in t.lanes {
                readable(tint, lane, 3.);
            }
        }
    }
}

#[test]
fn signals_read_against_lanes_scopes_and_meters() {
    for t in themes() {
        for signal in [t.accent, t.secondary, t.gold, t.danger] {
            readable(signal, t.scope, 3.);
            readable(signal, t.meter, 3.);
        }
        for signal in [t.accent, t.playhead, t.mute, t.secondary] {
            for lane in t.lanes.into_iter().chain(t.piano_rows) {
                readable(signal, lane, 3.);
            }
        }
    }
}
