//! Speaker-aware fold at import. The first eighteen Symphonia position bits
//! use WAVEFORMATEXTENSIBLE order. A zero mask means unlabelled channels.
use super::unsupported;
use oxitone_core::OxitoneError;

const FOLD: f64 = std::f64::consts::FRAC_1_SQRT_2;
const CENTER: [f64; 2] = [FOLD, FOLD];
const SUB: [f64; 2] = [0.5, 0.5];
const LEFT: [f64; 2] = [FOLD, 0.0];
const RIGHT: [f64; 2] = [0.0, FOLD];

fn speaker(position: u32) -> Result<[f64; 2], OxitoneError> {
    match position {
        0 => Ok([1., 0.]),
        1 => Ok([0., 1.]),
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
        0 => [1., 0.],
        1 => [0., 1.],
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

pub(super) fn downmix(channels: &[Vec<f32>], mut mask: u64) -> Result<Vec<Vec<f32>>, OxitoneError> {
    let count = channels.len();
    let weights: Vec<_> = if mask == 0 {
        (0..count).map(|i| unlabelled(i, count)).collect()
    } else {
        debug_assert_eq!(mask.count_ones() as usize, count);
        let mut weights = Vec::with_capacity(count);
        while mask != 0 {
            weights.push(speaker(mask.trailing_zeros())?);
            mask &= mask - 1;
        }
        weights
    };
    let frames = channels[0].len();
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for frame in 0..frames {
        let (mut l, mut r) = (Sum::default(), Sum::default());
        for (plane, &[lg, rg]) in channels.iter().zip(&weights) {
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
