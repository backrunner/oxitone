pub(crate) mod actions;
pub(crate) mod divider;
pub(crate) mod feedback;
pub(crate) mod layout;
#[cfg(test)]
#[path = "../../tests/unit/piano/layout.rs"]
pub(crate) mod layout_tests;
pub(crate) mod notes;
pub(crate) mod paint;
mod playback;
pub(crate) mod state;
pub(crate) mod tool_menu;
pub(crate) mod toolbar;
pub(crate) mod view;
