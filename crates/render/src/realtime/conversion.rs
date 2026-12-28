//! Control-thread allocation and worker-side conversion for a device stream.
use oxitone_dsp::resample::{FixedRatePlan, FixedRateResampler};
use oxitone_io_macos::StreamInfo;
use std::{sync::Arc, time::Duration};

use super::{layout::DeviceLayout, ring::SpscRing, RealtimeConfig};

pub(super) const SRC_SLACK: usize = 8;

/// Stereo polyphase resampler pair for the device-rate policy (worker
/// side; ≥100 dB SNR per 03 §数值精度 via the shared `FixedRateResampler`).
pub struct ResamplerPair {
    left: FixedRateResampler,
    right: FixedRateResampler,
    out_left: Vec<f32>,
    out_right: Vec<f32>,
}

impl ResamplerPair {
    /// `dev_block_frames` bounds one block's device-rate output.
    pub fn new(
        project_rate: f64,
        device_rate: f64,
        block_size: usize,
        dev_block_frames: usize,
    ) -> Self {
        let plan = FixedRatePlan::new(Default::default(), project_rate, device_rate);
        Self {
            left: plan.channel(block_size),
            right: plan.channel(block_size),
            out_left: vec![0.0; dev_block_frames + SRC_SLACK],
            out_right: vec![0.0; dev_block_frames + SRC_SLACK],
        }
    }

    /// Group delay in project-rate frames (counted into the latency
    /// report, 03 §低延迟和设备).
    pub fn group_delay_project_frames(&self) -> f64 {
        // The right half needs one more sample than the negative-time half.
        self.left.lookahead() as f64
    }

    /// Push one project-rate block; returns the produced interleaved
    /// device-rate frame count after layout conversion into `out`.
    pub(crate) fn process_block(
        &mut self,
        left: &[f32],
        right: &[f32],
        out: &mut [f32],
        layout: DeviceLayout,
    ) -> usize {
        let produced_left = self.left.process(left, &mut self.out_left);
        let produced_right = self.right.process(right, &mut self.out_right);
        debug_assert_eq!(produced_left.consumed, left.len());
        debug_assert_eq!(produced_right.consumed, right.len());
        debug_assert_eq!(produced_left.produced, produced_right.produced);
        let frames = produced_left.produced.min(produced_right.produced);
        layout.write(
            &self.out_left[..frames],
            &self.out_right[..frames],
            &mut out[..frames * layout.channels],
        );
        frames
    }
}

pub(super) fn valid_stream(info: &StreamInfo) -> bool {
    info.sample_rate.is_finite()
        && info.sample_rate >= 1.0
        && info.channels > 0
        && info.frames_per_slice > 0
        && info.max_frames_per_slice >= info.frames_per_slice
}

/// DirectCore can render only one complete project block per callback.
pub(super) fn direct_compatible(info: &StreamInfo, project_rate: f64, block_size: usize) -> bool {
    info.sample_rate == project_rate
        && info.frames_per_slice as usize == block_size
        && info.max_frames_per_slice == info.frames_per_slice
}

/// Frames of one project block at the device rate.
fn dev_block_frames(block_size: usize, project_rate: f64, device_rate: f64) -> usize {
    (block_size as f64 * device_rate / project_rate).ceil() as usize
}

/// Build the ring and optional resampler for a stream config (control
/// thread allocation).
pub(super) fn build_chain(
    info: &StreamInfo,
    config: &RealtimeConfig,
    project_sample_rate: f64,
    block_size: usize,
) -> (Arc<SpscRing>, Option<Box<ResamplerPair>>, usize) {
    let dev_block = dev_block_frames(block_size, project_sample_rate, info.sample_rate);
    let resample = info.sample_rate != project_sample_rate;
    let slice = info.max_frames_per_slice as usize;
    // A partially filled ring must always accept the next full worker
    // block until a complete callback can be read, even at fractional ratios.
    let reserve = if resample {
        dev_block - 1 + SRC_SLACK
    } else if info.max_frames_per_slice != info.frames_per_slice || !slice.is_multiple_of(dev_block)
    {
        // Even a block-aligned maximum can follow a shorter, unaligned pull.
        dev_block - 1
    } else {
        0
    };
    let ahead = config.render_ahead_blocks as usize * dev_block;
    let depth = ahead.max(slice + reserve.max(info.device_latency_frames as usize));
    let resampler = resample.then(|| {
        Box::new(ResamplerPair::new(
            project_sample_rate,
            info.sample_rate,
            block_size,
            dev_block,
        ))
    });
    (
        Arc::new(SpscRing::new(depth, info.channels as usize)),
        resampler,
        dev_block,
    )
}

/// Wait (bounded) until the worker has primed the ring, so the sink's
/// first callbacks don't underrun on startup silence. Runs on control
/// threads only (session start / monitor rebuild).
pub(super) fn prime_ring(ring: &SpscRing, info: &StreamInfo) {
    let target_frames = (ring.capacity_frames() / 2).max(info.max_frames_per_slice as usize);
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while ring.available_to_read_frames() < target_frames {
        if std::time::Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
