//! oxitone-bench — see .agents/docs/01-architecture.md for ownership boundaries.

/// Shared benchmark fixtures, also used by the realtime soak binary.
#[path = "../benches/common/mod.rs"]
pub mod common;

pub mod denormal;
