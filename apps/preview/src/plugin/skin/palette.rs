//! Derive every panel color from the device identity, once for the faceplate and once for its
//! displays. Displays stay dark on a light desktop, as a lit screen does on real equipment.
use super::identity::{Finish, Identity};
use crate::ui::theme::{contrast, mix, Theme};
use gpui::WindowAppearance;

/// Base under a shallow vertical falloff.
pub(crate) fn plate(identity: Identity, dark: bool) -> u32 {
    let tint = identity.accent;
    match (identity.finish, dark) {
        (Finish::Aurora, true) => mix(0x0f1119, tint, 0.055),
        (Finish::Aurora, false) => mix(0xf3f5fa, tint, 0.045),
        (Finish::Graphite, true) => 0x1b1d22,
        (Finish::Graphite, false) => 0xe8ebef,
        (Finish::Steel, true) => 0x1e2228,
        (Finish::Steel, false) => 0xdadee4,
        (Finish::Bronze, true) => 0x201e1d,
        (Finish::Bronze, false) => 0xede9e1,
        (Finish::Slate, true) => 0x15161a,
        (Finish::Slate, false) => 0xdfe2e7,
        (Finish::Glass, true) => 0x101318,
        (Finish::Glass, false) => 0xf1f4f7,
    }
}

/// Two color stops replace the old per-frame tiled materials. Keep labels
/// legible against both ends of the panel, including the light finish.
pub(super) fn stops(identity: Identity, dark: bool) -> [u32; 2] {
    let base = plate(identity, dark);
    let (lift, drop) = if dark { (0.032, 0.14) } else { (0.25, 0.034) };
    [mix(base, 0xffffff, lift), mix(base, 0x000000, drop)]
}

pub(crate) fn finish(identity: Identity, dark: bool) -> gpui::Background {
    use gpui::{linear_color_stop, linear_gradient, rgb};
    let [top, bottom] = stops(identity, dark);
    linear_gradient(
        180.,
        linear_color_stop(rgb(top), 0.),
        linear_color_stop(rgb(bottom), 1.),
    )
}

/// Shift `color` toward ink or paper until it reads on `surface`.
pub(crate) fn legible(color: u32, surface: u32, ratio: f32) -> u32 {
    let end = if contrast(0xffffff, surface) > contrast(0x000000, surface) {
        0xffffff
    } else {
        0x000000
    };
    (0..=20)
        .map(|step| mix(color, end, step as f32 * 0.05))
        .find(|c| contrast(*c, surface) >= ratio)
        .unwrap_or(end)
}

/// Controls, captions and navigation on the faceplate.
pub(crate) fn faceplate(mut t: Theme, identity: Identity) -> Theme {
    let base = plate(identity, t.dark);
    let (up, down) = if t.dark {
        (0xffffff, 0x000000)
    } else {
        (0xffffff, 0x101828)
    };
    // The brightest strip of the plate is the hardest place to read an accent.
    let bright = mix(base, up, if t.dark { 0.06 } else { 0. });
    t.panel = base;
    t.bg = mix(base, down, if t.dark { 0.45 } else { 0.07 });
    t.raised = mix(base, up, if t.dark { 0.055 } else { 0.55 });
    t.inset = mix(base, down, if t.dark { 0.52 } else { 0.065 });
    t.border = mix(base, if t.dark { up } else { down }, 0.10);
    t.border_strong = mix(base, if t.dark { up } else { down }, 0.21);
    t.button = mix(base, if t.dark { up } else { down }, 0.065);
    t.button_hover = mix(base, if t.dark { up } else { down }, 0.12);
    t.muted = legible(
        if t.dark { 0xb6beca } else { 0x464e5b },
        if t.dark { t.button_hover } else { t.bg },
        4.5,
    );
    t.accent = legible(identity.accent, bright, 4.5);
    t.secondary = legible(identity.second, bright, 4.5);
    t.on_accent = t.on_color(t.accent);
    t.selected = mix(base, t.accent, if t.dark { 0.20 } else { 0.15 });
    t.gold = legible(t.gold, bright, 4.5);
    t
}

/// Traces and labels behind the display glass.
pub(crate) fn screen(identity: Identity) -> Theme {
    let mut t = Theme::from_appearance(WindowAppearance::Dark);
    let glass = mix(0x090b0f, identity.accent, 0.025);
    t.muted = 0xaeb8c7;
    t.scope = glass;
    t.panel = glass;
    t.bg = mix(glass, 0x000000, 0.35);
    t.inset = mix(glass, 0xffffff, 0.035);
    t.raised = mix(glass, 0xffffff, 0.07);
    t.border = mix(glass, identity.accent, 0.20);
    t.border_strong = mix(glass, identity.accent, 0.36);
    t.button = mix(glass, 0xffffff, 0.08);
    t.button_hover = mix(glass, 0xffffff, 0.14);
    t.accent = identity.accent;
    t.secondary = identity.second;
    t.on_accent = t.on_color(t.accent);
    t.selected = mix(glass, t.accent, 0.20);
    t
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/skin/palette.rs"]
pub(super) mod tests;
