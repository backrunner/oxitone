//! Output sinks: the real CoreAudio HAL stream and a simulated sink used
//! by tests and the soak harness (macOS has no null device; the simulated
//! sink drives the same pull closure from a plain thread at the nominal
//! device period). Scheduling-jitter injection lives on the worker side
//! (`realtime::worker::JitterConfig`) because ring underruns are producer
//! starvation, never consumer lateness.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use oxitone_core::error::OxitoneError;
use oxitone_io_macos::{Pull, StreamInfo};

/// A started output stream. `Drop` must stop the device/thread.
pub trait RunningSink: Send {
    fn info(&self) -> &StreamInfo;
}

impl RunningSink for oxitone_io_macos::OutputStream {
    fn info(&self) -> &StreamInfo {
        oxitone_io_macos::OutputStream::info(self)
    }
}

pub struct SimulatedSinkConfig {
    pub sample_rate: f64,
    pub frames_per_slice: u32,
    pub channels: u32,
    pub latency_frames: u32,
    pub safety_offset_frames: u32,
}

impl SimulatedSinkConfig {
    pub(super) fn info(&self) -> StreamInfo {
        StreamInfo {
            device: 0,
            sample_rate: self.sample_rate,
            frames_per_slice: self.frames_per_slice,
            max_frames_per_slice: self.frames_per_slice,
            channels: self.channels,
            preferred_stereo: None,
            device_latency_frames: self.latency_frames,
            safety_offset_frames: self.safety_offset_frames,
            rate_adapted: false,
            diagnostics: Vec::new(),
        }
    }
}

/// Sink thread calling `pull` at the nominal device period.
pub struct SimulatedSink {
    info: StreamInfo,
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl SimulatedSink {
    pub fn start(config: SimulatedSinkConfig, mut pull: Pull) -> Result<Self, OxitoneError> {
        let info = config.info();
        let period =
            Duration::from_secs_f64(f64::from(config.frames_per_slice) / config.sample_rate);
        let channels = config.channels as usize;
        let max_frames = (config.frames_per_slice * 2).max(1024) as usize;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let join = std::thread::Builder::new()
            .name("oxitone-sim-sink".into())
            .spawn(move || {
                let mut scratch = vec![0.0f32; max_frames * channels];
                let frames = config.frames_per_slice as usize;
                let mut next = Instant::now();
                while !stop_thread.load(Ordering::Relaxed) {
                    pull(&mut scratch[..frames * channels]);
                    let now = Instant::now();
                    let (deadline, wait) = next_pull(next, now, period);
                    next = deadline;
                    std::thread::sleep(wait);
                }
            })
            .map_err(|e| {
                OxitoneError::new(
                    oxitone_core::error::codes::DEVICE_UNAVAILABLE,
                    format!("failed to spawn simulated sink thread: {e}"),
                )
            })?;
        Ok(Self {
            info,
            stop,
            join: Some(join),
        })
    }
}

/// Keep the nominal cadence while on time. A missed period starts a fresh
/// interval; an immediate second pull would fabricate consumer starvation.
fn next_pull(previous: Instant, now: Instant, period: Duration) -> (Instant, Duration) {
    let scheduled = previous + period;
    let wait = scheduled
        .checked_duration_since(now)
        .filter(|wait| !wait.is_zero())
        .unwrap_or(period);
    (now + wait, wait)
}

#[cfg(test)]
#[path = "../../tests/unit/realtime/sink.rs"]
mod tests;

impl RunningSink for SimulatedSink {
    fn info(&self) -> &StreamInfo {
        &self.info
    }
}

impl Drop for SimulatedSink {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}
