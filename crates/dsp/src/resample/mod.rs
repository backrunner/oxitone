//! Windowed-sinc polyphase resampling, shared by sample decode, device-rate
//! adaptation, encoder downsampling, and varispeed (`rate`/`repitch`) playback.
//! Quality target is ≥ 100 dB SNR (`03-audio-runtime-spec.md` §数值精度); the
//! playback position is an `f64` advanced once per output sample.

mod bank;
mod kernel;
mod sinc;
mod varispeed;

pub use bank::RationalSincBank;
pub(crate) use kernel::{kaiser, sinc};
pub use kernel::{CUTOFF, SINC_PHASES, SINC_TAPS};
pub use sinc::{FixedRatePlan, FixedRateResampler, Processed, SincResampler};
pub use varispeed::VarispeedReader;
