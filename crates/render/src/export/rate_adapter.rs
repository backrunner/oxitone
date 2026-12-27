//! Sample-rate compatibility resolver and streaming `Sinc512` adapter for lossy codecs.

use oxitone_core::wire::{AudioExportFormat, ResampleQuality};
use oxitone_core::OxitoneError;
use oxitone_dsp::resample::{FixedRatePlan, FixedRateResampler};

const MP3_AAC_RATES: [u32; 9] = [
    8_000, 11_025, 12_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000,
];

/// Map `render_rate` to a valid encoder sample rate for `format`.
pub fn resolve_target_sample_rate(format: AudioExportFormat, render_rate: u32) -> u32 {
    match format {
        AudioExportFormat::Wav => render_rate,
        AudioExportFormat::Flac => {
            if render_rate <= 96_000 {
                render_rate
            } else if render_rate % 44_100 == 0 {
                88_200
            } else {
                96_000
            }
        }
        AudioExportFormat::Ogg => {
            if render_rate <= 192_000 {
                render_rate
            } else if render_rate % 44_100 == 0 {
                176_400
            } else {
                192_000
            }
        }
        AudioExportFormat::Mp3 | AudioExportFormat::M4a | AudioExportFormat::Aac => {
            if MP3_AAC_RATES.contains(&render_rate) {
                render_rate
            } else if render_rate > 48_000 {
                if render_rate % 44_100 == 0 {
                    44_100
                } else {
                    48_000
                }
            } else {
                MP3_AAC_RATES
                    .iter()
                    .copied()
                    .find(|&r| r >= render_rate)
                    .unwrap_or(48_000)
            }
        }
    }
}

struct ResamplingState {
    resamplers: [FixedRateResampler; 2],
    in_rate: u32,
    out_rate: u32,
    total_in: u64,
    total_out: u64,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    zeros: Vec<f32>,
}

/// Transparent post-resampling Gibbs overshoot guard (`<= 0.985` linear bit-identical
/// passthrough; `> 0.985` C1 soft saturation bounded strictly below `1.0` so downsampling
/// a `0.0 dBFS`-limited mix never clips fixed-point FLAC or lossy encoders).
#[inline(always)]
fn guard_gibbs_overshoot(buf: &mut [f32]) {
    const KNEE: f32 = 0.985;
    const HEADROOM: f32 = 0.014;
    for x in buf {
        if !x.is_finite() {
            *x = 0.0;
        } else {
            let a = x.abs();
            if a > KNEE {
                *x = x.signum() * (KNEE + HEADROOM * ((a - KNEE) / HEADROOM).tanh());
            }
        }
    }
}

/// Pass-through or `Sinc512` streaming sample-rate adapter for one export file.
pub struct RateAdapter {
    inner: Option<ResamplingState>,
}

impl RateAdapter {
    pub fn new(in_rate: u32, out_rate: u32, max_block: usize) -> Self {
        if in_rate == out_rate {
            return Self { inner: None };
        }
        let block = max_block.max(1);
        let step = f64::from(in_rate) / f64::from(out_rate);
        let plan = FixedRatePlan::new(
            ResampleQuality::Sinc512,
            f64::from(in_rate),
            f64::from(out_rate),
        );
        let zeros = vec![0.0f32; block];
        let out_cap = ((block as f64 / step).ceil() as usize + 64).max(block);
        Self {
            inner: Some(ResamplingState {
                resamplers: [plan.channel(block), plan.channel(block)],
                in_rate,
                out_rate,
                total_in: 0,
                total_out: 0,
                out_l: vec![0.0; out_cap],
                out_r: vec![0.0; out_cap],
                zeros,
            }),
        }
    }

    pub fn process_block<F>(
        &mut self,
        left: &[f32],
        right: &[f32],
        mut emit: F,
    ) -> Result<(), OxitoneError>
    where
        F: FnMut(&[f32], &[f32]) -> Result<(), OxitoneError>,
    {
        if left.len() != right.len() || left.iter().chain(right).any(|v| !v.is_finite()) {
            return Err(OxitoneError::new(
                oxitone_core::codes::INVALID_PROJECT,
                "export requires equal-length finite PCM planes",
            ));
        }
        let Some(state) = &mut self.inner else {
            return emit(left, right);
        };
        state.total_in += left.len() as u64;
        let mut pos = 0usize;
        while pos < left.len() {
            let chunk_end = (pos + state.zeros.len()).min(left.len());
            let rl = state.resamplers[0].process(&left[pos..chunk_end], &mut state.out_l);
            let rr = state.resamplers[1].process(&right[pos..chunk_end], &mut state.out_r);
            debug_assert_eq!(rl, rr);
            pos += rl.consumed;
            if rl.produced > 0 {
                state.total_out += rl.produced as u64;
                guard_gibbs_overshoot(&mut state.out_l[..rl.produced]);
                guard_gibbs_overshoot(&mut state.out_r[..rl.produced]);
                emit(&state.out_l[..rl.produced], &state.out_r[..rl.produced])?;
            } else if rl.consumed == 0 {
                break;
            }
        }
        Ok(())
    }

    pub fn finish<F>(self, mut emit: F) -> Result<(), OxitoneError>
    where
        F: FnMut(&[f32], &[f32]) -> Result<(), OxitoneError>,
    {
        let Some(mut state) = self.inner else {
            return Ok(());
        };
        let expected_out = if state.total_in == 0 {
            0
        } else {
            oxitone_core::rescale_frame(state.total_in, state.in_rate, state.out_rate)
                .ok_or_else(|| {
                    OxitoneError::new(
                        oxitone_core::codes::INVALID_PROJECT,
                        "resampled frame count exceeds u64",
                    )
                })?
                .max(1)
        };
        while state.total_out < expected_out {
            let rl = state.resamplers[0].process(&state.zeros, &mut state.out_l);
            let rr = state.resamplers[1].process(&state.zeros, &mut state.out_r);
            debug_assert_eq!(rl, rr);
            let take = rl.produced.min((expected_out - state.total_out) as usize);
            if take > 0 {
                state.total_out += take as u64;
                guard_gibbs_overshoot(&mut state.out_l[..take]);
                guard_gibbs_overshoot(&mut state.out_r[..take]);
                emit(&state.out_l[..take], &state.out_r[..take])?;
            } else if rl.consumed == 0 {
                break;
            }
        }
        Ok(())
    }
}
