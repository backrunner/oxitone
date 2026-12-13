//! Pure-Rust Apple Silicon Metal compute runtime and custom DSP / BS-RoFormer operator launchers.

pub mod context;
pub mod dsp_ops;
pub mod mask_ops;
pub mod roformer_ops;

pub use context::{MetalContext, StemError, StemResult};
