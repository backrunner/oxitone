//! Design tokens: the non-color half of the design system (colors live in `theme.rs`).
//!
//! Values are logical pixels. Canvas painters use the raw `f32`; element builders wrap
//! them with `px()`. New UI picks the nearest token instead of a one-off literal, so
//! type, corner and control rhythm stay consistent across panels, windows and canvases.
use crate::ui::theme::Theme;
use gpui::{point, px, BoxShadow};

/// Type ramp. Chrome uses SMALL/BODY; dense canvases use NANO–CAPTION.
#[allow(dead_code)]
pub mod font {
    /// Meter scales, clip badges and other annotations inside tight canvases.
    pub const NANO: f32 = 8.;
    /// Overline labels, chip glyphs and compact counters.
    pub const MICRO: f32 = 9.;
    /// Secondary metadata, ruler subdivisions and status text.
    pub const CAPTION: f32 = 10.;
    /// Controls, list rows, tooltips and field values.
    pub const SMALL: f32 = 11.;
    /// Panel titles and primary row labels.
    pub const BODY: f32 = 12.;
    /// Window and dialog titles.
    pub const TITLE: f32 = 13.;
    /// Transport counters and large value readouts.
    pub const DISPLAY: f32 = 15.;
    pub const HEADING: f32 = 21.;
    pub const HERO: f32 = 34.;
}

/// Corner radii, from hairline marks to floating shells.
#[allow(dead_code)]
pub mod radius {
    /// Notes, meter segments and small marks.
    pub const XS: f32 = 2.;
    /// Chips, clips, fields and slots.
    pub const SM: f32 = 4.;
    /// Buttons, menu rows and tooltips.
    pub const MD: f32 = 6.;
    /// Tool groups, displays and internal windows.
    pub const LG: f32 = 8.;
    /// Popovers, dialogs and modal shells.
    pub const XL: f32 = 10.;
}

/// Spacing scale on a 2/4 px rhythm. Complete scales stay declared even when a step
/// is not yet used, so new UI picks a step instead of a literal.
#[allow(dead_code)]
pub mod space {
    pub const XXS: f32 = 2.;
    pub const XS: f32 = 4.;
    pub const SM: f32 = 6.;
    pub const MD: f32 = 8.;
    pub const LG: f32 = 12.;
    pub const XL: f32 = 16.;
    pub const XXL: f32 = 24.;
}

/// Control and chrome heights.
#[allow(dead_code)]
pub mod size {
    /// Latching chips such as Mute/Solo.
    pub const CHIP: f32 = 18.;
    /// Dense rows: inspector fields, rack slots, menu rows.
    pub const COMPACT: f32 = 22.;
    /// Default buttons, icon buttons and inputs.
    pub const CONTROL: f32 = 26.;
    /// Titlebar groups and recessed displays.
    pub const LARGE: f32 = 32.;
    /// Window title bar holding the transport.
    pub const TITLEBAR: f32 = 44.;
    /// Bottom status bar.
    pub const STATUS_BAR: f32 = 28.;
    /// Panel title bars (Arrangement, Piano roll, Mixer).
    pub const PANEL_HEADER: f32 = 34.;
    /// Tool rows under a panel header that hold grouped tools.
    pub const TOOLBAR: f32 = 38.;
    /// Width of an icon-only button.
    pub const ICON_BUTTON: f32 = 28.;
}

/// Stacking level of a surface; higher levels cast deeper shadows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Elevation {
    /// Tooltips, menus and popovers.
    Floating,
    /// Internal windows above the workspace.
    Window,
    /// Dialogs above a scrim.
    Modal,
}

/// Shadow stack for `level`, scaled by the palette's shadow strength.
pub fn elevation(theme: Theme, level: Elevation) -> Vec<BoxShadow> {
    // (contact opacity, ambient y offset, ambient blur, ambient spread, ambient opacity)
    let (near, far_y, far_blur, far_spread, far) = match level {
        Elevation::Floating => (0.6, 10., 28., 0., 1.),
        Elevation::Window => (0.5, 16., 40., -4., 1.),
        Elevation::Modal => (0.7, 20., 56., -6., 1.3),
    };
    let shade =
        |amount: f32| crate::app::preview::alpha(0x000000, (theme.shadow * amount).min(0.9));
    vec![
        BoxShadow {
            inset: false,
            color: shade(near).into(),
            offset: point(px(0.), px(2.)),
            blur_radius: px(6.),
            spread_radius: px(0.),
        },
        BoxShadow {
            inset: false,
            color: shade(far).into(),
            offset: point(px(0.), px(far_y)),
            blur_radius: px(far_blur),
            spread_radius: px(far_spread),
        },
    ]
}
