//! Hardware identity of the bundled devices: faceplate, knob caps, display glass and nameplate.
//! Materials are rendered once on the CPU and reused as cached sprites. Nothing here reads
//! parameters or audio; the panel passes the values it already shows.
pub(crate) mod cap;
pub(crate) mod faceplate;
pub(crate) mod glow;
pub(crate) mod identity;
pub(crate) mod nameplate;
pub(crate) mod palette;
mod pixels;
pub(crate) mod screen;
mod texture;
