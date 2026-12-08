//! Centered, zero-padded stereo STFT. Packing L+iR into one FFT preserves antiphase energy.
use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::sync::Arc;

pub(super) const BANDS: usize = 80;
pub(super) const HOP: usize = 256;
pub(super) const LOW_WINDOW: usize = 4096;
pub(super) const HIGH_WINDOW: usize = 1024;
pub(super) const CROSSOVER: f64 = 650.;
pub(super) const FLOOR: f32 = -84.;
pub(super) const BAND_PEAK_BOUNDARIES: [f64; 5] = [80., 250., 1000., 4000., 8000.];
pub(super) fn max_hz(rate: u32) -> f64 {
    20_000f64.min(f64::from(rate) * 0.5)
}

pub(super) fn band_hz(band: f64, rate: u32) -> f64 {
    20. * (max_hz(rate) / 20.).powf(band / (BANDS - 1) as f64)
}

struct Window {
    fft: Arc<dyn Fft<f32>>,
    input: Vec<Complex32>,
    bins: Vec<Complex32>,
    scratch: Vec<Complex32>,
    hann: Vec<f32>,
    bands: Vec<(usize, usize, usize)>,
    filled: usize,
    center: u64,
}
impl Window {
    fn new(size: usize, rate: u32, low: bool, planner: &mut FftPlanner<f32>) -> Self {
        let fft = planner.plan_fft_forward(size);
        let bin = |b: f64| band_hz(b, rate) * size as f64 / f64::from(rate);
        let bands = (0..BANDS)
            .filter(|&b| (band_hz(b as f64, rate) < CROSSOVER) == low)
            .map(|b| {
                let first = (bin(b as f64 - 0.5).ceil() as usize).clamp(1, size / 2 - 1);
                let last = (bin(b as f64 + 0.5).floor() as usize).clamp(1, size / 2 - 1);
                if first > last {
                    let near = (bin(b as f64).round() as usize).clamp(1, size / 2 - 1);
                    (b, near, near)
                } else {
                    (b, first, last)
                }
            })
            .collect();
        Self {
            scratch: vec![Complex32::default(); fft.get_inplace_scratch_len()],
            fft,
            input: vec![Complex32::default(); size],
            bins: vec![Complex32::default(); size],
            hann: (0..size)
                .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / size as f32).cos())
                .collect(),
            bands,
            filled: size / 2,
            center: 0,
        }
    }
    fn push(&mut self, sample: Complex32, grid: &mut [[f32; BANDS]], length: u64) {
        if self.center >= length {
            return;
        }
        self.input[self.filled] = sample;
        self.filled += 1;
        let size = self.input.len();
        if self.filled < size {
            return;
        }
        for ((out, sample), window) in self.bins.iter_mut().zip(&self.input).zip(&self.hann) {
            *out = sample * window;
        }
        self.fft
            .process_with_scratch(&mut self.bins, &mut self.scratch);
        let col = column(self.center, length, grid.len());
        let scale = 4. / (size * size) as f32;
        for &(band, first, last) in &self.bands {
            let mut peak = 0f32;
            for i in first..=last {
                peak = peak.max(self.bins[i].norm_sqr() + self.bins[size - i].norm_sqr());
            }
            grid[col][band] = grid[col][band].max(peak * scale);
        }
        self.input.copy_within(HOP.., 0);
        self.filled = size - HOP;
        self.center += HOP as u64;
    }
}

pub(super) fn column(frame: u64, length: u64, count: usize) -> usize {
    ((u128::from(frame) * count as u128 / u128::from(length)) as usize).min(count - 1)
}
pub(super) struct Spectrum {
    windows: [Window; 2],
    pub grid: Vec<[f32; BANDS]>,
    length: u64,
}
impl Spectrum {
    pub fn new(rate: u32, length: u64, columns: usize, planner: &mut FftPlanner<f32>) -> Self {
        Self {
            windows: [
                Window::new(LOW_WINDOW, rate, true, planner),
                Window::new(HIGH_WINDOW, rate, false, planner),
            ],
            grid: vec![[0.; BANDS]; columns],
            length,
        }
    }
    pub fn push(&mut self, left: &[f32], right: &[f32]) {
        for w in &mut self.windows {
            for (&l, &r) in left.iter().zip(right) {
                w.push(Complex32::new(l, r), &mut self.grid, self.length);
            }
        }
    }
    pub fn finish(&mut self) {
        for w in &mut self.windows {
            while w.center < self.length {
                w.push(Complex32::default(), &mut self.grid, self.length);
            }
        }
    }
    /// Peak-bin dBFS in six frequency bands. Each row shares its frame interval with the RMS columns.
    pub fn band_peaks(&self, rate: u32) -> (BandLevels, Vec<BandLevels>) {
        let groups: [usize; BANDS] = std::array::from_fn(|i| {
            BAND_PEAK_BOUNDARIES.partition_point(|&hz| hz <= band_hz(i as f64, rate))
        });
        let db = |power: [f32; 6]| power.map(|v| (v > 0.).then(|| 10. * f64::from(v).log10()));
        let mut all = [0f32; 6];
        let mut columns = Vec::with_capacity(self.grid.len());
        for column in &self.grid {
            let mut row = [0f32; 6];
            for (&value, &group) in column.iter().zip(&groups) {
                row[group] = row[group].max(value);
            }
            for (total, value) in all.iter_mut().zip(row) {
                *total = total.max(value);
            }
            columns.push(db(row));
        }
        (db(all), columns)
    }
}

type BandLevels = [Option<f64>; 6];

#[cfg(test)]
#[path = "../../tests/unit/inspection/spectrum.rs"]
mod tests;
