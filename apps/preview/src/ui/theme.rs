//! Semantic colors selected from the window's current system appearance.
//!
//! Surfaces are layered from `bg` (gutters behind panels) through `panel` (toolbars,
//! headers), `raised` (cards, selected tools) and `inset` (recessed displays/wells).
//! Text has three levels: `text`, `muted` (secondary, 4.5:1) and `faint` (tertiary
//! marks and disabled glyphs, 3:1). Sizes, radii and elevation live in `ui_tokens`.
use gpui::{Font, FontFeatures, FontStyle, FontWeight, WindowAppearance};
use std::sync::Arc;

/// System UI typeface (SF Pro on macOS) for chrome and canvas labels.
pub const UI_FONT: &str = ".SystemUIFont";

/// System font with tabular figures so counters and readouts never jitter.
pub fn numeric_font(weight: FontWeight) -> Font {
    Font {
        family: UI_FONT.into(),
        features: FontFeatures(Arc::new(vec![("tnum".into(), 1)])),
        fallbacks: None,
        weight,
        style: FontStyle::Normal,
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub bg: u32,
    pub panel: u32,
    pub raised: u32,
    pub inset: u32,
    pub border: u32,
    pub border_strong: u32,
    pub text: u32,
    pub muted: u32,
    pub faint: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub gold: u32,
    pub playhead: u32,
    pub danger: u32,
    pub button: u32,
    pub button_hover: u32,
    pub selected: u32,
    pub mute: u32,
    pub solo: u32,
    pub lanes: [u32; 2],
    pub piano_rows: [u32; 2],
    pub keys: [u32; 2],
    pub key_text: [u32; 2],
    pub scope: u32,
    pub meter: u32,
    pub secondary: u32,
    pub tracks: [u32; 8],
    pub shadow: f32,
}

impl Theme {
    pub fn from_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self {
                dark: true,
                bg: 0x07080b,
                panel: 0x14161b,
                raised: 0x1d2027,
                inset: 0x0a0b0f,
                border: 0x242832,
                border_strong: 0x373d4a,
                text: 0xeceef3,
                muted: 0x9aa2b1,
                faint: 0x6c7484,
                accent: 0x5ee0c4,
                on_accent: 0x06241e,
                gold: 0xffbd5c,
                playhead: 0xffa24d,
                danger: 0xff7a6b,
                button: 0x21252d,
                button_hover: 0x2c313b,
                selected: 0x173a35,
                mute: 0x5aa9ff,
                solo: 0xf5c84c,
                lanes: [0x101217, 0x0d0f13],
                piano_rows: [0x191c22, 0x12141a],
                keys: [0xd6d9e0, 0x14161b],
                key_text: [0x2a2e35, 0xc6ccd6],
                scope: 0x0c0e12,
                meter: 0x07080a,
                secondary: 0x7fb4ff,
                tracks: [
                    0x4fd8c0, 0xf4b860, 0xb49cff, 0x6fb2ff, 0xff8297, 0xa2dc74, 0xff9d62, 0x4fcbea,
                ],
                shadow: 0.5,
            },
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self {
                dark: false,
                bg: 0xdfe3ea,
                panel: 0xfafbfd,
                raised: 0xffffff,
                inset: 0xe9edf3,
                border: 0xd0d6df,
                border_strong: 0xbac1cb,
                text: 0x1c2330,
                muted: 0x536072,
                faint: 0x6f7a8b,
                accent: 0x096452,
                on_accent: 0xffffff,
                gold: 0x8a5a06,
                playhead: 0xe0640c,
                danger: 0xb3362a,
                button: 0xeceff3,
                button_hover: 0xdfe4ea,
                selected: 0xd6ece6,
                mute: 0x2f7fe0,
                solo: 0xe0a800,
                lanes: [0xffffff, 0xf9fafb],
                piano_rows: [0xffffff, 0xeef1f5],
                keys: [0xffffff, 0x2b313b],
                key_text: [0x4a5565, 0xe4ebf4],
                scope: 0xf4f6fa,
                meter: 0xdde3ea,
                secondary: 0x276394,
                tracks: [
                    0x0a826f, 0x99611b, 0x7254aa, 0x306cb7, 0xbd4358, 0x4a7d36, 0xb55c24, 0x087d98,
                ],
                shadow: 0.14,
            },
        }
    }

    /// Wash over time beyond the edited range (past a Pattern's length or the song end).
    /// It stays editable, so the overlay dims rather than hides the grid beneath.
    pub fn out_of_range(self) -> gpui::Rgba {
        if self.dark {
            crate::app::preview::alpha(0x000000, 0.3)
        } else {
            crate::app::preview::alpha(0x5a6678, 0.08)
        }
    }

    /// Diagonal hatch drawn over `out_of_range` so the boundary reads without color.
    pub fn hatch(self) -> gpui::Background {
        gpui::pattern_slash(
            crate::app::preview::alpha(self.text, if self.dark { 0.06 } else { 0.08 }),
            1.,
            6.,
        )
    }

    pub fn track(self, index: usize) -> u32 {
        self.tracks[index % self.tracks.len()]
    }

    /// Readable text color (black or white) for a solid fill of `color`. Pure black is
    /// required for the guarantee: one of the two always reaches 4.5:1 on any fill.
    pub fn on_color(self, color: u32) -> u32 {
        const INK: u32 = 0x000000;
        if contrast(INK, color) >= contrast(0xffffff, color) {
            INK
        } else {
            0xffffff
        }
    }

    /// A single tinted surface keeps the title and notes together.
    pub fn clip_body(self, tint: u32, selected: bool, enabled: bool) -> u32 {
        if !enabled {
            return self.button;
        }
        let amount = match (self.dark, selected) {
            (true, false) => 0.20,
            (true, true) => 0.34,
            (false, false) => 0.16,
            (false, true) => 0.23,
        };
        mix(self.lanes[0], tint, amount)
    }

    /// Title band of an unselected clip, between its body and the solid selected header.
    pub fn clip_band(self, tint: u32) -> u32 {
        mix(self.lanes[0], tint, if self.dark { 0.36 } else { 0.26 })
    }

    pub fn clip_title(self, tint: u32) -> u32 {
        mix(tint, self.text, 0.62)
    }

    /// Clip header fill: a softened band in dark mode, a deepened band in light mode.
    pub fn clip_header(self, color: u32) -> u32 {
        if self.dark {
            mix(color, self.panel, 0.18)
        } else {
            mix(color, 0x000000, 0.14)
        }
    }

    /// Note/content color painted on top of a tinted clip body.
    pub fn clip_content(self, color: u32) -> u32 {
        if self.dark {
            mix(color, 0xffffff, 0.25)
        } else {
            mix(color, 0x000000, 0.12)
        }
    }
}

/// Linear blend from `a` toward `b` by `amount` in 0..=1.
pub fn mix(a: u32, b: u32, amount: f32) -> u32 {
    let channel = |shift: u32| {
        let x = ((a >> shift) & 0xff) as f32;
        let y = ((b >> shift) & 0xff) as f32;
        ((x + (y - x) * amount.clamp(0., 1.)).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

/// WCAG relative luminance of an sRGB color.
pub fn luminance(color: u32) -> f32 {
    let linear = |shift: u32| {
        let v = ((color >> shift) & 0xff) as f32 / 255.;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
}

/// WCAG contrast ratio between two colors.
pub fn contrast(a: u32, b: u32) -> f32 {
    let (x, y) = (luminance(a) + 0.05, luminance(b) + 0.05);
    x.max(y) / x.min(y)
}
