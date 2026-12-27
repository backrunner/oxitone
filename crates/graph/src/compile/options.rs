//! Audio clock validation shared by the plan, asset preparation and plugin host.
use oxitone_core::{codes, wire::ProjectSnapshot, OxitoneError};

/// Compile-time overrides; unset fields fall back to the snapshot values.
#[derive(Debug, Clone, Default)]
pub struct CompileOptions {
    pub sample_rate: Option<u32>,
    pub block_size: Option<u32>,
    pub seed: Option<u64>,
    /// Extra seconds the tempo-lane bake covers past the project timeline
    /// (03-audio-runtime-spec.md §Tempo automation 烘焙). Default 0.
    pub tail_seconds: Option<f64>,
    /// Honor Track solo during playback; exports default to all unmuted Tracks.
    pub respect_solo: bool,
    /// Optional resampling quality tier for sample preparation.
    pub resample_quality: Option<oxitone_core::wire::ResampleQuality>,
}

impl CompileOptions {
    /// Validate both the persisted clock and any overrides before constructing
    /// sample-rate-dependent DSP or loading native plugin instances.
    pub fn audio_config(&self, snapshot: &ProjectSnapshot) -> Result<(u32, u32), OxitoneError> {
        crate::validate::audio_clock(snapshot.sample_rate, snapshot.block_size)?;
        let rate = self.sample_rate.unwrap_or(snapshot.sample_rate);
        let block = self.block_size.unwrap_or(snapshot.block_size);
        crate::validate::audio_clock(rate, block)?;
        if let Some(tail) = self.tail_seconds {
            if !tail.is_finite() || tail < 0.0 || tail * f64::from(rate) >= u64::MAX as f64 {
                return Err(OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    "tailSeconds must be finite, nonnegative and fit the frame clock",
                    "tailSeconds",
                ));
            }
        }
        Ok((rate, block))
    }
}
