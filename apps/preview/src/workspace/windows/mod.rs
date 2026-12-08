pub(crate) mod chrome;
pub(crate) mod close;
pub(crate) mod drag;
pub(crate) mod internal;
pub(crate) mod internal_frame;
pub(crate) mod manager;
#[cfg(test)]
#[path = "../../../tests/unit/workspace/windows/manager.rs"]
pub(crate) mod manager_tests;
pub(crate) mod navigation;
