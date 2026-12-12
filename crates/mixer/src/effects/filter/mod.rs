#[cfg(feature = "effects-full")]
pub mod bass_contour;
#[cfg(feature = "effects-full")]
pub mod dynamic_eq;
pub mod eq;
pub mod filter;
#[cfg(feature = "effects-full")]
pub mod isolator;
#[cfg(feature = "effects-full")]
pub mod nonlinear_filter;
#[cfg(feature = "effects-full")]
pub mod resonator;
#[cfg(feature = "effects-full")]
pub mod spectral_balancer;
mod state_variable;
