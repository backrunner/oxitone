//! Sample-clocked Hann spectrum. UI polls may deliver zero, one or several hops.
use super::fft::{dominant_peak, hz_max, map_log_spectrum, FftScratch};
use super::oscilloscope::channels;
use super::Params;
use std::collections::VecDeque;

const LOG_POINTS: usize = 512;
const RELEASE_DB_PER_SEC: f32 = 7.5;

/// Draw overlapping bands on the log axis. Neighbouring contributions are
/// Gaussian in power (-6 dB at up to 1/24 octave). Taking the strongest keeps
/// narrow tones at full level, including at the two ends of the display.
pub(crate) fn envelope(bins: &[f32], rate: f64, smoothing: f64) -> impl Iterator<Item = f32> + '_ {
    let octaves = (hz_max(rate) / 20.).log2();
    let width = bins.len().saturating_sub(1) as f64 * smoothing.clamp(0., 1.) / (24. * octaves);
    let radius = (width * (180_f64 / 6.).sqrt()).floor() as usize;
    let falloff = if radius == 0 {
        0.
    } else {
        (6. / width.powi(2)) as f32
    };
    bins.iter().enumerate().map(move |(i, &db)| {
        let start = i.saturating_sub(radius);
        let end = (i + radius + 1).min(bins.len());
        bins[start..end]
            .iter()
            .enumerate()
            .fold(db, |peak, (j, &v)| {
                let distance = i.abs_diff(start + j) as f32;
                peak.max(v - falloff * distance * distance)
            })
    })
}

#[derive(Default)]
pub struct SpectrumState {
    ring: VecDeque<[f32; 2]>,
    pending: usize,
    primary_db: Vec<f32>,
    secondary_db: Vec<f32>,
    peak_hold_db: Vec<f32>,
    sample_rate: f64,
    peak: Option<(f64, f32)>,
    fft_size: usize,
    mode: i32,
    left: Vec<f32>,
    right: Vec<f32>,
    bands: Vec<f32>,
}

impl SpectrumState {
    pub(super) fn restart_window(&mut self) {
        self.ring.clear();
        self.pending = 0;
    }

    pub fn push(
        &mut self,
        interleaved: &[f32],
        sample_rate: f64,
        fft: &mut FftScratch,
        p: &Params<'_>,
    ) -> bool {
        let fft_size = match p.i("resolution", 1) {
            0 => 1024,
            2 => 4096,
            _ => 2048,
        };
        let mode = p.i("channelMode", 0);
        let mut changed =
            self.sample_rate != sample_rate || self.mode != mode || self.fft_size != fft_size;
        if changed {
            *self = Self {
                sample_rate,
                fft_size,
                mode,
                ring: VecDeque::with_capacity(fft_size),
                ..Self::default()
            };
        }
        let hop = (fft_size / 2).min((sample_rate / 30.).round().max(1.) as usize);
        let seconds = (hop as f64 / sample_rate) as f32;
        let smoothing = (p.v("smoothing", 0.65) * 0.92).clamp(0., 0.92) as f32;
        let retention = smoothing.powf(seconds * 30.);
        let hold = p.b("peakHold", true);
        if !hold && !self.peak_hold_db.is_empty() {
            self.peak_hold_db.clear();
            changed = true;
        }
        for &frame in interleaved.as_chunks::<2>().0 {
            if self.ring.len() == fft_size {
                self.ring.pop_front();
            }
            self.ring.push_back(frame);
            self.pending += 1;
            if self.ring.len() == fft_size && self.pending >= hop {
                self.pending = 0;
                self.analyze(fft, retention, hold, seconds);
                changed = true;
            }
        }
        changed
    }

    fn analyze(&mut self, fft: &mut FftScratch, retention: f32, hold: bool, seconds: f32) {
        self.left.clear();
        self.right.clear();
        for &frame in &self.ring {
            let [l, r] = channels(frame, self.mode);
            self.left.push(l);
            self.right.push(r);
        }
        let size = self.fft_size;
        if self.mode == 0 {
            fft.stereo_db(&self.left, &self.right, size);
        } else {
            fft.compute_db(&self.left, size);
        }
        self.peak = dominant_peak(&fft.raw_db, self.sample_rate, size);
        map_log_spectrum(
            &fft.raw_db,
            self.sample_rate,
            size,
            0.,
            LOG_POINTS,
            &mut self.bands,
        );
        smooth(&mut self.primary_db, &self.bands, retention);
        if hold {
            self.peak_hold_db.resize(LOG_POINTS, -180.);
            let decay = RELEASE_DB_PER_SEC * seconds;
            for ((held, &instant), &display) in self
                .peak_hold_db
                .iter_mut()
                .zip(&self.bands)
                .zip(&self.primary_db)
            {
                *held = (*held - decay).max(instant).max(display);
            }
        }
        if self.mode != 0 {
            fft.compute_db(&self.right, size);
            map_log_spectrum(
                &fft.raw_db,
                self.sample_rate,
                size,
                0.,
                LOG_POINTS,
                &mut self.bands,
            );
            smooth(&mut self.secondary_db, &self.bands, retention);
        }
    }

    pub(super) fn primary_db(&self) -> &[f32] {
        &self.primary_db
    }

    pub(super) fn secondary_db(&self) -> &[f32] {
        &self.secondary_db
    }

    pub(super) fn peak_hold_db(&self) -> &[f32] {
        &self.peak_hold_db
    }

    pub(super) fn peak(&self) -> Option<(f64, f32)> {
        self.peak
    }

    pub(super) fn displayed_mode(&self) -> Option<i32> {
        (!self.primary_db.is_empty()).then_some(self.mode)
    }
}

/// A quiet FFT bin must not pull a loud neighbor in time down toward the dB floor.
fn smooth(display: &mut Vec<f32>, bands: &[f32], retention: f32) {
    if display.is_empty() || retention == 0. {
        display.clear();
        display.extend_from_slice(bands);
        return;
    }
    let power = |db: f32| 10_f64.powf(f64::from(db) * 0.1);
    for (db, &current) in display.iter_mut().zip(bands) {
        let previous = f64::from(retention);
        *db = (10. * (power(*db) * previous + power(current) * (1. - previous)).log10()) as f32;
    }
}
