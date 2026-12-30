#[cfg(target_os = "macos")]
mod arming;
mod bank;
pub(crate) mod builtin;
mod compression;
pub(crate) mod controls;
pub(crate) mod editor_options;
mod envelope;
pub(crate) mod graph;
pub(crate) mod graph_aux;
#[cfg(target_os = "macos")]
mod inspector;
pub(crate) mod install;
pub(crate) mod library;
pub(crate) mod lifecycle;
mod panel;
mod panel_edit;
mod readouts;
mod resizing;
mod samples;
mod sections;
#[cfg(target_os = "macos")]
mod stack;
pub(crate) mod synth;
pub(crate) mod tape;
#[cfg(target_os = "macos")]
pub(crate) mod timing;
pub(crate) mod vst3;
pub(crate) mod vst3_files;
pub(crate) mod watch;
