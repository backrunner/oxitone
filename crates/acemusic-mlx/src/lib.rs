//! Unified Apple Silicon ACE-Music-V1-Flash (`vendor/acemusic-mlx`) and Pure-Rust Metal
//! Suno 2/4/12/16-stem BS-RoFormer separation engine & MCP daemon for Oxitone DAW.

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub const SUPPORTED_PLATFORM: bool = true;

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
pub const SUPPORTED_PLATFORM: bool = false;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod cli;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod generated_mix;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod metal;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod service;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod stems;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod weights;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use acemusic_daemon as daemon;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use acemusic_mlx::*;

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
#[path = "../tests/unit/lib_probe.rs"]
mod tests;
