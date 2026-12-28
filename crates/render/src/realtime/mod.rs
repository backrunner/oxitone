//! Realtime device playback: render-ahead worker + SPSC ring + CoreAudio
//! HAL output (03-audio-runtime-spec.md §低延迟和设备, §线程模型与平滑
//! 播放, §CPU 尖峰防线). See `session` for the threading map.

mod conversion;
pub mod diagnostics;
mod direct;
pub mod layout;
#[cfg(test)]
#[path = "../../tests/unit/realtime/metronome.rs"]
mod metronome_tests;
#[cfg(test)]
#[path = "../../tests/unit/realtime/retirement.rs"]
mod retirement_tests;
pub use crate::ring;
mod session;
mod sink;
#[cfg(test)]
#[path = "../../tests/unit/realtime/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/realtime/capacity.rs"]
mod capacity_tests;
#[cfg(test)]
#[path = "../../tests/unit/realtime/profile.rs"]
mod profile;
#[cfg(test)]
#[path = "../../tests/unit/realtime/variable_slices.rs"]
mod variable_slices;
pub(crate) mod wake;
mod worker;

pub use diagnostics::{event_codes, DiagnosticEvent, DiagnosticsSnapshot, RtCounters, Severity};
pub use session::{OutputLatencyReport, RealtimeConfig, RealtimeSession, SessionStartError};
pub use sink::SimulatedSinkConfig;
pub use worker::{JitterConfig, TransportCmd, TransportMirror};
