//! Double-precision radix-2 FFT for control-thread table building and analysis. It is never
//! called from audio code, which uses the partitioned single-precision transform instead.

use core::f64::consts::TAU;

/// Twiddles for one power-of-two length.
pub struct Fft {
    roots: Vec<(f64, f64)>,
}

impl Fft {
    pub fn new(size: usize) -> Self {
        assert!(size.is_power_of_two() && size >= 2);
        let roots = (0..size / 2)
            .map(|i| {
                let (sin, cos) = (-TAU * i as f64 / size as f64).sin_cos();
                (cos, sin)
            })
            .collect();
        Self { roots }
    }

    pub fn size(&self) -> usize {
        self.roots.len() * 2
    }

    /// In-place forward transform of `(re, im)` pairs, unscaled.
    pub fn forward(&self, data: &mut [(f64, f64)]) {
        let size = self.size();
        assert_eq!(data.len(), size);
        let shift = usize::BITS - size.trailing_zeros();
        for i in 0..size {
            let j = i.reverse_bits() >> shift;
            if i < j {
                data.swap(i, j);
            }
        }
        let mut half = 1;
        while half < size {
            let stride = size / (2 * half);
            for block in data.chunks_exact_mut(2 * half) {
                let (low, high) = block.split_at_mut(half);
                for ((a, b), &(c, s)) in low
                    .iter_mut()
                    .zip(high)
                    .zip(self.roots.iter().step_by(stride))
                {
                    let (u, v) = (b.0 * c - b.1 * s, b.1 * c + b.0 * s);
                    *b = (a.0 - u, a.1 - v);
                    *a = (a.0 + u, a.1 + v);
                }
            }
            half *= 2;
        }
    }

    /// One cycle of the Fourier series with `(sine, cosine)` coefficients, ordered from the
    /// first harmonic. Harmonics above the Nyquist bin are ignored.
    pub fn series(&self, partials: &[(f64, f64)]) -> Vec<f64> {
        let mut data = vec![(0., 0.); self.size()];
        for (bin, &(sin, cos)) in data[1..=self.size() / 2].iter_mut().zip(partials) {
            *bin = (cos, sin);
        }
        self.forward(&mut data);
        data.into_iter().map(|(re, _)| re).collect()
    }
}

#[cfg(test)]
#[path = "../tests/unit/fft.rs"]
mod tests;
