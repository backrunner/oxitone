//! Mixer engine tests: send pre/post semantics, masterSendRatio, mute/solo,
//! sidechain detector routing, topological determinism and sample-level PDC
//! alignment.

#[path = "bus/common.rs"]
mod common;
#[path = "bus/pdc_and_determinism.rs"]
mod pdc_and_determinism;
#[path = "bus/precision.rs"]
mod precision;
#[path = "bus/sends_and_controls.rs"]
mod sends_and_controls;
