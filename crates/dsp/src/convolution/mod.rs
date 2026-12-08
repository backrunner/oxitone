//! Uniform 256-frame real-FFT partitions with SoA half-spectrum MAC.
//! Plans, spectra and scratch are prepared off-thread.
//! Streaming accepts any block boundaries, with exactly one partition of latency.

mod rfft;

use rfft::{Complex, HalfSpectrum, RealFft512, HALF, PART};

pub struct PartitionedConvolver {
    fft: &'static RealFft512,
    impulse: Vec<HalfSpectrum>,
    history: Vec<HalfSpectrum>,
    scratch: HalfSpectrum,
    fft_buf: [Complex; PART],
    input: [f32; PART],
    output: [f32; PART],
    overlap: [f32; PART],
    fill: usize,
    position: usize,
    active_partitions: usize,
}

impl PartitionedConvolver {
    /// Callers validate the resource budget and finite impulse before constructing.
    pub fn new(impulse: &[f32]) -> Self {
        let fft = RealFft512::shared();
        let mut fft_buf = [Complex::default(); PART];
        let mut spectra = Vec::with_capacity(impulse.len().div_ceil(PART).max(1));
        for chunk in impulse.chunks(PART) {
            let mut spec = HalfSpectrum::default();
            fft.forward_zero_padded(chunk, &mut fft_buf, &mut spec);
            spectra.push(spec);
        }
        if spectra.is_empty() {
            spectra.push(HalfSpectrum::default());
        }
        let count = spectra.len();
        Self {
            fft,
            history: vec![HalfSpectrum::default(); count],
            impulse: spectra,
            scratch: HalfSpectrum::default(),
            fft_buf: [Complex::default(); PART],
            input: [0.; PART],
            output: [0.; PART],
            overlap: [0.; PART],
            fill: 0,
            position: 0,
            active_partitions: 0,
        }
    }

    #[inline]
    pub fn next(&mut self, input: f32) -> f32 {
        let out = self.output[self.fill];
        self.input[self.fill] = input;
        self.fill += 1;
        if self.fill == PART {
            self.partition();
            self.fill = 0;
        }
        out
    }

    fn partition(&mut self) {
        let current = &mut self.history[self.position];
        self.fft
            .forward_zero_padded(&self.input, &mut self.fft_buf, current);
        if self.active_partitions < self.impulse.len() {
            self.active_partitions += 1;
        }
        self.scratch.clear();
        let count = self.history.len();
        let acc_re = &mut self.scratch.re;
        let acc_im = &mut self.scratch.im;
        let mut hist_idx = self.position;
        for p in 0..self.active_partitions {
            let h = &self.impulse[p];
            let x = &self.history[hist_idx];
            self.scratch.dc += h.dc * x.dc;
            self.scratch.nyq += h.nyq * x.nyq;
            let h_re = &h.re;
            let h_im = &h.im;
            let x_re = &x.re;
            let x_im = &x.im;
            for k in 0..PART {
                let hr = h_re[k];
                let hi = h_im[k];
                let xr = x_re[k];
                let xi = x_im[k];
                acc_re[k] += hr * xr - hi * xi;
                acc_im[k] += hr * xi + hi * xr;
            }
            hist_idx = if hist_idx == 0 {
                count - 1
            } else {
                hist_idx - 1
            };
        }
        self.fft.inverse(&self.scratch, &mut self.fft_buf);
        for k in 0..HALF {
            let c = self.fft_buf[k];
            self.output[2 * k] = crate::ftz::flush_denormal(c.re + self.overlap[2 * k]);
            self.output[2 * k + 1] = crate::ftz::flush_denormal(c.im + self.overlap[2 * k + 1]);
            let tail = self.fft_buf[HALF + k];
            self.overlap[2 * k] = crate::ftz::flush_denormal(tail.re);
            self.overlap[2 * k + 1] = crate::ftz::flush_denormal(tail.im);
        }
        self.position += 1;
        if self.position == count {
            self.position = 0;
        }
    }

    pub fn latency_frames(&self) -> usize {
        PART
    }

    pub fn reset(&mut self) {
        for h in &mut self.history {
            h.clear();
        }
        self.input.fill(0.);
        self.output.fill(0.);
        self.overlap.fill(0.);
        self.fill = 0;
        self.position = 0;
        self.active_partitions = 0;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/convolution/mod.rs"]
mod tests;
