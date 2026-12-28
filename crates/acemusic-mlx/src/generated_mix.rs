//! The ACE soft knee acts on individual samples. Check reconstructed peaks
//! before publishing the mastered mix or sending the same samples to RoFormer.

use acemusic_mlx::{GenerationOutput, MasteringStats, DEFAULT_CEILING_DBTP, SAMPLE_RATE};
use oxitone_dsp::meter::DeliveryPeakMeter;

use crate::metal::{StemError, StemResult};

pub(crate) fn prepare_generated_mix(out: &mut GenerationOutput) -> StemResult<()> {
    finish_mix(
        &mut out.pcm_interleaved_f32,
        out.sample_frames,
        out.sample_rate,
        out.metrics.mastering.as_mut(),
    )
}

fn finish_mix(
    pcm: &mut [f32],
    frames: usize,
    rate: u32,
    mastering: Option<&mut MasteringStats>,
) -> StemResult<()> {
    if rate != SAMPLE_RATE
        || frames == 0
        || frames.checked_mul(2) != Some(pcm.len())
        || pcm.iter().any(|x| !x.is_finite())
    {
        return Err(StemError::Audio(
            "ACE must return complete, finite stereo frames at 48000 Hz".into(),
        ));
    }
    let Some(stats) = mastering else {
        return Ok(());
    };
    let peak = reconstructed_peak(pcm);
    if !peak.is_finite() {
        return Err(StemError::Audio("Invalid ACE reconstructed peak".into()));
    }
    let ceiling = 10_f64.powf(f64::from(DEFAULT_CEILING_DBTP) / 20.);
    if peak <= ceiling {
        return Ok(());
    }

    // Leave a few millionths of headroom for float32 rounding in the PCM and
    // the equivalent composed polyphase meter. Link both channels and leave
    // the envelope, relative stem levels, time base and frame count intact.
    let gain = (ceiling / peak) * (1. - 32. * f64::from(f32::EPSILON));
    let mut sample_peak = 0_f32;
    for s in pcm {
        *s = (f64::from(*s) * gain) as f32;
        sample_peak = sample_peak.max(s.abs());
    }
    stats.applied_gain_db += (20. * gain.log10()) as f32;
    stats.peak_after_dbfs = (20. * f64::from(sample_peak).log10()) as f32;
    Ok(())
}

fn reconstructed_peak(pcm: &[f32]) -> f64 {
    const BLOCK: usize = 1024;
    let mut meter = DeliveryPeakMeter::new();
    let mut block = [0.; BLOCK];
    let mut peak = 0_f64;
    let (frames, _) = pcm.as_chunks::<2>();
    for ch in 0..2 {
        for chunk in frames.chunks(BLOCK) {
            let samples = &mut block[..chunk.len()];
            for (sample, pair) in samples.iter_mut().zip(chunk) {
                *sample = pair[ch];
            }
            meter.add_block(samples);
        }
        peak = peak.max(meter.finish_channel());
    }
    peak
}

#[cfg(test)]
#[path = "../tests/unit/generated_mix.rs"]
mod tests;
