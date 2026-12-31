//! Allocation-reusing Hann FFT, log-frequency mapping, and pitch readout helpers.
use crate::plugin::plot::signal::tangent;

/// Reusable scratch buffers for radix-2 Cooley-Tukey FFT on the UI thread.
pub struct FftScratch {
    real: Vec<f64>,
    imag: Vec<f64>,
    hann: Vec<f64>,
    hann_size: usize,
    roots: Vec<(f64, f64)>,
    left_power: Vec<f64>,
    pub raw_db: Vec<f32>,
}

impl Default for FftScratch {
    fn default() -> Self {
        Self {
            real: Vec::with_capacity(4096),
            imag: Vec::with_capacity(4096),
            hann: Vec::with_capacity(4096),
            hann_size: 0,
            roots: Vec::new(),
            left_power: Vec::new(),
            raw_db: Vec::with_capacity(2048),
        }
    }
}

impl FftScratch {
    /// Compute Hann-windowed magnitude spectrum in dBFS into `self.raw_db` (`n / 2` bins).
    /// `n` must be a power of two >= 16. `1.0` peak sine measures `0.0 dBFS`.
    pub fn compute_db(&mut self, samples: &[f32], n: usize) {
        self.transform(samples, n);
        self.finish(n, false);
    }

    /// Mean channel power before logarithms or band pooling. Opposite phases retain
    /// their energy and large finite samples never pass through a float32 square.
    pub fn stereo_db(&mut self, left: &[f32], right: &[f32], n: usize) {
        self.transform(left, n);
        self.left_power.clear();
        self.left_power
            .extend((0..n / 2).map(|i| self.real[i].powi(2) + self.imag[i].powi(2)));
        self.transform(right, n);
        self.finish(n, true);
    }

    fn transform(&mut self, samples: &[f32], n: usize) {
        debug_assert!(n.is_power_of_two() && n >= 16);
        if self.roots.len() < n / 2 {
            self.roots = (0..n / 2)
                .map(|i| (-std::f64::consts::TAU * i as f64 / n as f64).sin_cos())
                .collect();
        }
        if self.hann_size != n {
            self.hann.resize(n, 0.0);
            let denom = (n - 1) as f64;
            for (i, w) in self.hann.iter_mut().enumerate() {
                *w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / denom).cos();
            }
            self.hann_size = n;
        }
        self.real.resize(n, 0.0);
        self.imag.resize(n, 0.0);
        self.real.fill(0.0);
        self.imag.fill(0.0);

        let used = samples.len().min(n);
        let offset = n - used;
        for (i, &sample) in samples[samples.len() - used..].iter().enumerate() {
            let idx = offset + i;
            let val = if sample.is_finite() {
                f64::from(sample)
            } else {
                0.0
            };
            self.real[idx] = val * self.hann[idx];
        }

        let log2_n = n.trailing_zeros();
        for i in 0..n {
            let reverse = i.reverse_bits() >> (usize::BITS - log2_n);
            if i < reverse {
                self.real.swap(i, reverse);
            }
        }

        let mut size = 2;
        while size <= n {
            let half = size / 2;
            let stride = self.roots.len() / half;
            for start in (0..n).step_by(size) {
                for offset in 0..half {
                    let (sin, cos) = self.roots[stride * offset];
                    let left = start + offset;
                    let right = left + half;
                    let r = self.real[right] * cos - self.imag[right] * sin;
                    let im = self.real[right] * sin + self.imag[right] * cos;
                    self.real[right] = self.real[left] - r;
                    self.imag[right] = self.imag[left] - im;
                    self.real[left] += r;
                    self.imag[left] += im;
                }
            }
            size *= 2;
        }
    }

    fn finish(&mut self, n: usize, stereo: bool) {
        // The symmetric Hann window sums to (n - 1) / 2.
        let scale = (4.0 / (n - 1) as f64).powi(2);
        self.raw_db.resize(n / 2, -180.0);
        for i in 0..n / 2 {
            let mut power = self.real[i].powi(2) + self.imag[i].powi(2);
            if stereo {
                power = (power + self.left_power[i]) * 0.5;
            }
            if i == 0 {
                power *= 0.25;
            }
            self.raw_db[i] = ((power * scale).max(1e-18).log10() * 10.) as f32;
        }
    }
}

pub fn hz_max(sample_rate: f64) -> f64 {
    20_000.0_f64.min(sample_rate.max(8000.0) * 0.49)
}

/// Map `raw_db` onto `points` logarithmically spaced bands in `20 Hz .. hz_max(sample_rate)`.
/// Pool every bin inside each band, interpolating only for bands without an FFT center.
pub fn map_log_spectrum(
    raw_db: &[f32],
    sample_rate: f64,
    fft_size: usize,
    tilt_db_per_oct: f64,
    points: usize,
    out: &mut Vec<f32>,
) {
    out.clear();
    out.reserve(points);
    if raw_db.len() < 2 || points < 2 {
        out.resize(points, -180.0);
        return;
    }
    let f_min = 20.0_f64;
    let f_max = hz_max(sample_rate).max(f_min * 2.0);
    let ratio = f_max / f_min;
    let max_bin = raw_db.len() - 1;
    let denom = (points - 1) as f64;
    for i in 0..points {
        let uc = i as f64 / denom;
        let u0 = ((i as f64 - 0.5).max(0.0)) / denom;
        let u1 = ((i as f64 + 0.5).min(denom)) / denom;
        let hz = f_min * ratio.powf(uc);
        let f0 = f_min * ratio.powf(u0);
        let f1 = f_min * ratio.powf(u1);
        let b0 = (f0 * fft_size as f64 / sample_rate).ceil().max(1.0) as usize;
        let b1 = (f1 * fft_size as f64 / sample_rate).floor() as usize;
        let db = if b1 >= b0 && b0 <= max_bin {
            let end = b1.min(max_bin);
            raw_db[b0..=end].iter().copied().fold(-180.0_f32, f32::max)
        } else {
            let bin = (hz * fft_size as f64 / sample_rate).clamp(1.0, max_bin as f64);
            let lo = (bin.floor() as usize).min(max_bin);
            let hi = (lo + 1).min(max_bin);
            let t = (bin - lo as f64) as f32;
            // The lowest FFT bins can span dozens of screen pixels. Use bounded
            // tangents through their centers, without inventing peaks in empty bands.
            let a = raw_db[lo];
            let b = raw_db[hi];
            let slope = b - a;
            let m0 = tangent(a - raw_db[lo - 1], slope);
            let m1 = tangent(slope, raw_db[(hi + 1).min(max_bin)] - b);
            a + t * (m0 + t * (3. * slope - 2. * m0 - m1 + t * (m0 + m1 - 2. * slope)))
        };
        let tilt = (tilt_db_per_oct * (hz / 1000.0).log2()) as f32;
        out.push(db + tilt);
    }
}

/// Find dominant peak `(frequency_hz, level_db)` using quadratic dB interpolation.
pub fn dominant_peak(raw_db: &[f32], sample_rate: f64, fft_size: usize) -> Option<(f64, f32)> {
    if raw_db.len() < 3 {
        return None;
    }
    let bin_hz = sample_rate / fft_size as f64;
    let hi = (hz_max(sample_rate) / bin_hz).floor() as usize;
    let lo = (20. / bin_hz).ceil() as usize;
    let (idx, &peak_db) = raw_db
        .iter()
        .enumerate()
        .take(hi + 1)
        .skip(lo.max(1))
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    if peak_db <= -120.0 {
        return None;
    }
    let mut bin = idx as f64;
    if idx > 1 && idx + 1 < raw_db.len() {
        let a = f64::from(raw_db[idx - 1]);
        let b = f64::from(raw_db[idx]);
        let c = f64::from(raw_db[idx + 1]);
        let denom = a - 2.0 * b + c;
        if denom.abs() > 1e-6 {
            let delta = (0.5 * (a - c) / denom).clamp(-0.5, 0.5);
            bin += delta;
        }
    }
    let hz = (bin * bin_hz).clamp(20., hz_max(sample_rate));
    Some((hz, peak_db))
}

pub fn hz_to_note(hz: f64) -> String {
    if !hz.is_finite() || hz <= 0.0 {
        return "—".into();
    }
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let midi = 69.0 + 12.0 * (hz / 440.0).log2();
    let nearest = midi.round() as i32;
    let cents = ((midi - f64::from(nearest)) * 100.0).round() as i32;
    let name = NAMES[nearest.rem_euclid(12) as usize];
    let octave = nearest.div_euclid(12) - 1;
    format!("{name}{octave} {cents:+}c")
}

pub fn format_hz(hz: f64) -> String {
    if hz >= 1000.0 {
        format!("{:.2} kHz", hz / 1000.0)
    } else if hz >= 100.0 {
        format!("{hz:.0} Hz")
    } else {
        format!("{hz:.1} Hz")
    }
}
