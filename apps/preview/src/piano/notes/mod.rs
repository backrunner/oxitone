pub(crate) mod brush;
pub(crate) mod clipboard;
pub(crate) mod commit;
#[cfg(test)]
#[path = "../../../tests/unit/piano/notes/drag_projection.rs"]
pub(crate) mod drag_projection_tests;
pub(crate) mod edit;
pub(crate) mod gesture;
pub(crate) mod selection;
pub(crate) mod transform;
pub(crate) mod velocity;
#[cfg(test)]
#[path = "../../../tests/unit/piano/notes/velocity.rs"]
pub(crate) mod velocity_tests;
