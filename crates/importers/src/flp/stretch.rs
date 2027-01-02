//! Time stretching of audio channels (`EV_CHAN_SAMPLER_PARAMS` 215) and of single clips.

use super::event_ids::CHAN_TYPE_AUDIO_CLIP;
use super::raw::RawFlpProject;
use crate::diagnostics::DiagnosticCollector;
use crate::ir::{ContentLength, ImportedStretch};

const TIME_OFFSET: usize = 96;
const MODE_RESAMPLE: i32 = 0;
/// Smallest bit pattern of a normal `f32`; no tick count gets this large.
const MIN_FLOAT_BITS: u32 = 0x0080_0000;
const MAX_TIME: f64 = u32::MAX as f64;

/// The time stretching knobs of a channel.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RawFlpStretch {
    /// TIME: what the whole sample is stretched to, in half ticks. 0 is "(none)".
    pub time: f64,
    /// PITCH in cents. It never changes the length.
    pub pitch_cents: i32,
    /// MUL. Every known project has 0 (100%) here, so other values are not understood.
    pub multiplier: i32,
    pub mode: i32,
}

pub fn decode_channel_stretch(bytes: &[u8]) -> Option<RawFlpStretch> {
    let word = |index: usize| {
        let at = TIME_OFFSET + 4 * index;
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    Some(RawFlpStretch {
        time: decode_time(word(0)?),
        pitch_cents: word(1)? as i32,
        multiplier: word(2)? as i32,
        mode: word(3)? as i32,
    })
}

/// FL 25 stores TIME as `f32`; earlier versions store an integer.
fn decode_time(bits: u32) -> f64 {
    if bits < MIN_FLOAT_BITS {
        return f64::from(bits);
    }
    let time = f64::from(f32::from_bits(bits));
    if time > 0.0 && time <= MAX_TIME {
        time
    } else {
        0.0
    }
}

impl RawFlpStretch {
    /// How a clip of this channel plays; `factor` is the clip's own stretch.
    pub fn for_clip(self, factor: f64, ppq: u16) -> Option<ImportedStretch> {
        if self.time == 0.0 && self.pitch_cents == 0 && factor == 1.0 {
            return None;
        }
        let length = if self.time > 0.0 {
            ContentLength::Beats(self.time / (2.0 * f64::from(ppq)) * factor)
        } else {
            ContentLength::Native(factor)
        };
        Some(ImportedStretch {
            length,
            pitch_cents: self.pitch_cents,
            resample: self.mode == MODE_RESAMPLE && self.pitch_cents == 0,
        })
    }
}

/// Stretching is imported for audio clips only, and without MUL.
pub(super) fn report_unsupported_stretch(
    raw: &RawFlpProject,
    diagnostics: &mut DiagnosticCollector,
) {
    for channel in raw.channels.values() {
        let stretch = channel.stretch;
        let source = || Some(format!("channels[{}]", channel.index));
        if channel.chan_type == CHAN_TYPE_AUDIO_CLIP {
            if stretch.multiplier != 0 {
                diagnostics.warn(
                    "FLP_STRETCH_MULTIPLIER_IGNORED",
                    format!(
                        "audio clip {:?} has a stretch multiplier (MUL), which is not imported",
                        channel.resolved_name()
                    ),
                    source(),
                );
            }
        } else if channel.sample_path.is_some() && (stretch.time != 0.0 || stretch.pitch_cents != 0)
        {
            diagnostics.warn(
                "FLP_SAMPLER_STRETCH_IGNORED",
                format!(
                    "sampler {:?} uses time stretching or pitch shifting, which is imported for audio clips only",
                    channel.resolved_name()
                ),
                source(),
            );
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/flp_stretch.rs"]
mod tests;
