//! Command palette: one searchable list of actions, views, tracks, devices and plugins.
//! It only calls existing commands, so each entry behaves like its button or shortcut.
mod catalog;
mod input;
pub(crate) mod search;
pub(crate) mod view;

use gpui::ScrollHandle;

#[derive(Default)]
pub struct Palette {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    pub scroll: ScrollHandle,
}
