//! Resource-backed stereo convolution. All IR decoding/resampling occurs before construction.

use std::sync::Arc;

use oxitone_core::OxitoneError;

pub const MAX_IMPULSE_FRAMES: usize = 262144;

/// Maximum resampled IR frames allowed at `sample_rate` (preserves the ~5.46 s
/// ceiling above 48 kHz so 96 kHz / 192 kHz renders do not reject valid IRs).
pub fn max_impulse_frames_for_rate(sample_rate: f64) -> usize {
    let scale = (sample_rate / 48_000.0).max(1.0);
    (MAX_IMPULSE_FRAMES as f64 * scale).ceil() as usize
}

pub struct Impulse {
    pub channels: [Vec<f32>; 2],
    pub sample_rate: f64,
}

pub trait ImpulseProvider {
    fn impulse(&self, sample_id: &str) -> Result<Impulse, OxitoneError>;

    fn prepared_sample(
        &self,
        sample_id: &str,
    ) -> Result<Arc<oxitone_graph::PreparedSample>, OxitoneError> {
        let ir = self.impulse(sample_id)?;
        let [left, right] = ir.channels;
        Ok(Arc::new(oxitone_graph::PreparedSample::from_pcm(
            vec![left, right],
            ir.sample_rate.round().max(1.0) as u32,
        )))
    }
}

#[cfg(feature = "effects-full")]
mod dsp;

#[cfg(feature = "effects-full")]
pub use dsp::{from_impulse, ConvolverPlugin};
