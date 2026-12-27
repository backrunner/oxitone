//! Speaker-aware fold at import. The first eighteen Symphonia position bits
//! use WAVEFORMATEXTENSIBLE order. A zero mask means unlabelled channels.
use super::unsupported;
use crate::types::{ChannelLayoutAction, DecodedSample};
use oxitone_core::OxitoneError;

const FOLD: f64 = std::f64::consts::FRAC_1_SQRT_2;
pub(super) const CENTER: [f64; 2] = [FOLD, FOLD];
pub(super) const SUB: [f64; 2] = [0.5, 0.5];
pub(super) const LEFT: [f64; 2] = [FOLD, 0.0];
pub(super) const RIGHT: [f64; 2] = [0.0, FOLD];

pub(super) const FRONT_LEFT: [f64; 2] = [1., 0.];
pub(super) const FRONT_RIGHT: [f64; 2] = [0., 1.];

pub(super) fn speaker(position: u32) -> Result<[f64; 2], OxitoneError> {
    match position {
        0 => Ok(FRONT_LEFT),
        1 => Ok(FRONT_RIGHT),
        2 | 8 | 11 | 13 | 16 => Ok(CENTER),
        3 => Ok(SUB),
        4 | 6 | 9 | 12 | 15 => Ok(LEFT),
        5 | 7 | 10 | 14 | 17 => Ok(RIGHT),
        _ => Err(unsupported("unsupported speaker position")),
    }
}

// Preserve the documented unlabelled 3.0, quad, 5.0, 5.1 and paired
// surround orders. An unpaired rear center feeds both outputs.
fn unlabelled(index: usize, count: usize) -> [f64; 2] {
    match index {
        0 => FRONT_LEFT,
        1 => FRONT_RIGHT,
        2 if count != 4 => CENTER,
        3 if count >= 6 => SUB,
        i if count >= 7 && count % 2 == 1 && i == count - 1 => CENTER,
        i if i % 2 == usize::from(count == 5) => LEFT,
        _ => RIGHT,
    }
}

/// Neumaier summation keeps quiet center or surround contributions when
/// higher-level channels cancel. Import runs on the control thread.
#[derive(Default)]
struct Sum {
    value: f64,
    residual: f64,
}

impl Sum {
    fn add(&mut self, x: f64) {
        let next = self.value + x;
        self.residual += if self.value.abs() >= x.abs() {
            (self.value - next) + x
        } else {
            (x - next) + self.value
        };
        self.value = next;
    }
    fn finish(self) -> f32 {
        (self.value + self.residual) as f32
    }
}

pub(super) enum Order {
    /// WAVE order, or zero for a source with no position metadata.
    Mask(u64),
    /// Explicit plane order, e.g. a center-first Core Audio layout.
    Explicit(Vec<[f64; 2]>),
}

impl Order {
    pub(super) fn apply(self, sample: &mut DecodedSample) -> Result<(), OxitoneError> {
        let count = sample.channels.len();
        let weights = match self {
            Self::Mask(mask) if mask != 0 && mask.count_ones() as usize != count => {
                return Err(unsupported("channel mask does not match PCM planes"))
            }
            Self::Mask(_) if count <= 2 => return Ok(()),
            Self::Mask(0) => (0..count).map(|i| unlabelled(i, count)).collect(),
            Self::Mask(mut mask) => {
                let mut weights = Vec::with_capacity(count);
                while mask != 0 {
                    weights.push(speaker(mask.trailing_zeros())?);
                    mask &= mask - 1;
                }
                weights
            }
            Self::Explicit(weights) => {
                if weights.len() != count {
                    return Err(unsupported("channel layout does not match PCM planes"));
                }
                if count <= 2 {
                    if weights == [FRONT_RIGHT, FRONT_LEFT] {
                        sample.channels.swap(0, 1);
                    }
                    return Ok(());
                }
                weights
            }
        };
        sample.channels = downmix(&sample.channels, &weights)?;
        sample.metadata.channel_layout_action = ChannelLayoutAction::DownmixedToStereo;
        Ok(())
    }
}

fn downmix(channels: &[Vec<f32>], weights: &[[f64; 2]]) -> Result<Vec<Vec<f32>>, OxitoneError> {
    let frames = channels[0].len();
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for frame in 0..frames {
        let (mut l, mut r) = (Sum::default(), Sum::default());
        for (plane, &[lg, rg]) in channels.iter().zip(weights) {
            let x = f64::from(plane[frame]);
            l.add(lg * x);
            r.add(rg * x);
        }
        let (l, r) = (l.finish(), r.finish());
        if !l.is_finite() || !r.is_finite() {
            return Err(unsupported("stereo downmix exceeds finite float32 range"));
        }
        left.push(l);
        right.push(r);
    }
    Ok(vec![left, right])
}
