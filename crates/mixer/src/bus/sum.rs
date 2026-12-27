//! Bus contributions stay wide until a plugin, fader or output needs planar f32.
//! All storage, including delay history, is allocated when building the graph.
use crate::DelayLine;

pub(super) struct StereoSum {
    // All contributors in one process call cover the same frame count.
    // A cleared sum has implicit zeros, even after a shorter previous call.
    empty: bool,
    left: Vec<f64>,
    right: Vec<f64>,
}

impl StereoSum {
    pub fn new(block: usize) -> Self {
        Self {
            empty: true,
            left: vec![0.; block],
            right: vec![0.; block],
        }
    }

    pub fn clear(&mut self) {
        self.empty = true;
    }

    pub fn is_empty(&self) -> bool {
        self.empty
    }

    fn materialize(&mut self, frames: usize) {
        if self.empty {
            self.left[..frames].fill(0.);
            self.right[..frames].fill(0.);
            self.empty = false;
        }
    }

    #[inline]
    pub fn add(&mut self, left: &[f32], right: &[f32], frames: usize) {
        let (l, r) = (&mut self.left[..frames], &mut self.right[..frames]);
        let (left, right) = (&left[..frames], &right[..frames]);
        if self.empty {
            for n in 0..frames {
                l[n] = f64::from(left[n]);
                r[n] = f64::from(right[n]);
            }
            self.empty = false;
        } else {
            for n in 0..frames {
                l[n] += f64::from(left[n]);
                r[n] += f64::from(right[n]);
            }
        }
    }

    #[inline]
    pub fn add_sum(&mut self, source: &Self, frames: usize) {
        if source.empty {
            return;
        }
        let (l, r) = (&mut self.left[..frames], &mut self.right[..frames]);
        let (left, right) = (&source.left[..frames], &source.right[..frames]);
        if self.empty {
            l.copy_from_slice(left);
            r.copy_from_slice(right);
            self.empty = false;
        } else {
            for n in 0..frames {
                l[n] += left[n];
                r[n] += right[n];
            }
        }
    }

    #[inline]
    pub fn add_delayed(
        &mut self,
        delay: &mut DelayLine,
        left: &[f32],
        right: &[f32],
        gain: f32,
        frames: usize,
    ) {
        if delay.delay_frames() == 0 {
            if gain == 0. {
                return;
            }
            if gain == 1. {
                self.add(left, right, frames);
                return;
            }
        }
        self.materialize(frames);
        delay.process_add_to(
            &left[..frames],
            &right[..frames],
            gain,
            &mut self.left[..frames],
            &mut self.right[..frames],
        );
    }

    #[inline]
    pub fn write(&self, left: &mut [f32], right: &mut [f32], frames: usize) {
        let (left, right) = (&mut left[..frames], &mut right[..frames]);
        if self.empty {
            left.fill(0.);
            right.fill(0.);
            return;
        }
        let (l, r) = (&self.left[..frames], &self.right[..frames]);
        for n in 0..frames {
            left[n] = l[n] as f32;
            right[n] = r[n] as f32;
        }
    }
}

/// Direct channel contributions can wait for a longer route. Narrowing
/// inside this delay would lose the residual before the paths meet.
pub(super) struct SumDelay {
    history: Vec<[f64; 2]>,
    pos: usize,
}

impl SumDelay {
    pub fn new(frames: usize) -> Self {
        Self {
            history: vec![[0.; 2]; frames],
            pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.history.fill([0.; 2]);
        self.pos = 0;
    }

    #[inline]
    fn exchange(&mut self, input: [f64; 2]) -> [f64; 2] {
        let out = std::mem::replace(&mut self.history[self.pos], input);
        self.pos += 1;
        if self.pos == self.history.len() {
            self.pos = 0;
        }
        out
    }

    pub fn align(&mut self, sum: &mut StereoSum, frames: usize) {
        if self.history.is_empty() {
            return;
        }
        sum.materialize(frames);
        for n in 0..frames {
            [sum.left[n], sum.right[n]] = self.exchange([sum.left[n], sum.right[n]]);
        }
    }

    pub fn stage(&mut self, sum: &StereoSum, left: &mut [f32], right: &mut [f32], frames: usize) {
        if self.history.is_empty() {
            sum.write(left, right, frames);
            return;
        }
        for n in 0..frames {
            let input = if sum.empty {
                [0.; 2]
            } else {
                [sum.left[n], sum.right[n]]
            };
            let [l, r] = self.exchange(input);
            left[n] = l as f32;
            right[n] = r as f32;
        }
    }
}
