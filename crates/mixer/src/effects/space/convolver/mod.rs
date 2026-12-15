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
pub(super) fn synthetic_room(rate: f64) -> Impulse {
    let length = (rate * 0.35) as usize;
    let room_lp = 1.0 - (1.0 - 0.35_f64).powf(48_000.0 / rate);
    let channels = std::array::from_fn(|ch| {
        let mut seed = 0x739abc2fu32.wrapping_add(ch as u32 * 89131);
        let mut low = 0.;
        (0..length)
            .map(|i| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let noise = seed as f64 / u32::MAX as f64 * 2. - 1.;
                low += room_lp * (noise - low);
                let time = i as f64 / rate;
                let diffuse = low
                    * (-24. * time).exp()
                    * (time / 0.02).min(1.)
                    * 0.018
                    * (48000. / rate).sqrt();
                let early = if [0.007, 0.013, 0.023, 0.037]
                    .iter()
                    .any(|t| i == ((t + ch as f64 * 0.0007) * rate) as usize)
                {
                    0.2 * (-24. * time).exp()
                } else {
                    0.
                };
                (diffuse + early) as f32
            })
            .collect()
    });
    Impulse {
        channels,
        sample_rate: rate,
    }
}

#[cfg(feature = "effects-full")]
mod dsp;

#[cfg(feature = "effects-full")]
pub use dsp::{from_impulse, ConvolverPlugin};
