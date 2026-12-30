pub(crate) mod daw;
#[cfg(target_os = "macos")]
mod desktop;
pub(crate) mod editing;
#[cfg(target_os = "macos")]
mod explore;
#[cfg(target_os = "macos")]
mod generator;
pub(crate) mod mixer;
pub(crate) mod navigation;
pub(crate) mod panel_frames;
pub(crate) mod plugins;
pub(crate) mod pointer;
pub(crate) mod presentation;
pub(crate) mod runner;
pub(crate) mod scroll;
#[cfg(target_os = "macos")]
pub(crate) mod surface;
pub(crate) mod tape_frames;
#[cfg(target_os = "macos")]
mod timing;
pub(crate) mod ui_review;
#[cfg(target_os = "macos")]
mod window_image;

/// Developer captures should not steal keyboard focus from another application.
/// Passive timing observes the display link on an exposed background window.
/// Offscreen probes drive the layer directly and need no visible window.
pub(crate) fn background() -> bool {
    offscreen()
        || tape_frames::passive()
        || panel_frames::Cadence::read() == Some(panel_frames::Cadence::Passive)
        || (std::env::var_os("OXITONE_PREVIEW_CAPTURE").is_some()
            && std::env::var("OXITONE_PREVIEW_CAPTURE_BACKGROUND").as_deref() == Ok("1")
            && panel_frames::Cadence::read().is_none()
            && !tape_frames::foreground())
}

fn offscreen() -> bool {
    matches!(
        panel_frames::Cadence::read(),
        Some(panel_frames::Cadence::Forced | panel_frames::Cadence::Stress)
    )
}

/// Only explicit simulated probes may remove the inactive-window interval.
pub(crate) fn window_defaults() -> gpui::WindowOptions {
    let mut options = gpui::WindowOptions {
        focus: !background(),
        show: !offscreen(),
        ..Default::default()
    };
    if tape_frames::uncapped()
        || panel_frames::Cadence::read().is_some_and(panel_frames::Cadence::uncapped)
    {
        options.inactive_frame_interval = None;
    }
    options
}
