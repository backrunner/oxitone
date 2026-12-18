//! Real-time Hann FFT log-frequency spectrum analyzer state.
use super::fft::{dominant_peak, map_log_spectrum, FftScratch};
use super::Params;
use std::collections::VecDeque;

const LOG_POINTS: usize = 512;

#[derive(Default)]
pub struct SpectrumState {
    ring: VecDeque<[f32; 2]>,
    primary_db: Vec<f32>,
    secondary_db: Vec<f32>,
    peak_hold_db: Vec<f32>,
    sample_rate: f64,
    peak_freq: Option<f64>,
    peak_db: f32,
    fft_size: usize,
    mode: i32,
    mono_scratch: Vec<f32>,
    alt_scratch: Vec<f32>,
    inst_primary: Vec<f32>,
    inst_secondary: Vec<f32>,
}

impl SpectrumState {
    pub fn push(
        &mut self,
        interleaved: &[f32],
        sample_rate: f64,
        fft: &mut FftScratch,
        p: &Params<'_>,
    ) {
        if self.sample_rate != sample_rate {
            *self = Self {
                sample_rate,
                ..Self::default()
            };
        }
        for frame in interleaved.chunks_exact(2) {
            if self.ring.len() >= 4096 {
                self.ring.pop_front();
            }
            self.ring.push_back([frame[0], frame[1]]);
        }
        let fft_size = match p.i("resolution", 1) {
            0 => 1024,
            2 => 4096,
            _ => 2048,
        };
        let mode = p.i("channelMode", 0);
        let smoothing = (p.v("smoothing", 0.65) * 0.92).clamp(0.0, 0.92) as f32;
        let peak_hold = p.b("peakHold", true);
        if self.mode != mode || self.fft_size != fft_size {
            self.fft_size = fft_size;
            self.mode = mode;
            self.primary_db.clear();
            self.secondary_db.clear();
            self.peak_hold_db.clear();
        }

        self.mono_scratch.clear();
        self.alt_scratch.clear();
        let start = self.ring.len().saturating_sub(fft_size);
        for &[l, r] in self.ring.iter().skip(start) {
            match mode {
                1 => {
                    self.mono_scratch.push(l);
                    self.alt_scratch.push(r);
                }
                2 => {
                    self.mono_scratch.push(0.5 * (l + r));
                    self.alt_scratch.push(0.5 * (l - r));
                }
                _ => self.mono_scratch.push(0.5 * (l + r)),
            }
        }

        fft.compute_db(&self.mono_scratch, fft_size);
        if let Some((hz, db)) = dominant_peak(&fft.raw_db, sample_rate, fft_size) {
            self.peak_freq = Some(hz);
            self.peak_db = db;
        } else {
            self.peak_freq = None;
            self.peak_db = -180.0;
        }
        map_log_spectrum(
            &fft.raw_db,
            sample_rate,
            fft_size,
            0.0,
            LOG_POINTS,
            &mut self.inst_primary,
        );
        if self.primary_db.len() != LOG_POINTS {
            self.primary_db.resize(LOG_POINTS, -180.0);
        }
        for (dst, &src) in self.primary_db.iter_mut().zip(&self.inst_primary) {
            *dst = if *dst <= -179.0 {
                src
            } else {
                *dst * smoothing + src * (1.0 - smoothing)
            };
        }

        if mode != 0 {
            fft.compute_db(&self.alt_scratch, fft_size);
            map_log_spectrum(
                &fft.raw_db,
                sample_rate,
                fft_size,
                0.0,
                LOG_POINTS,
                &mut self.inst_secondary,
            );
            if self.secondary_db.len() != LOG_POINTS {
                self.secondary_db.resize(LOG_POINTS, -180.0);
            }
            for (dst, &src) in self.secondary_db.iter_mut().zip(&self.inst_secondary) {
                *dst = if *dst <= -179.0 {
                    src
                } else {
                    *dst * smoothing + src * (1.0 - smoothing)
                };
            }
        } else {
            self.secondary_db.clear();
        }

        if peak_hold {
            if self.peak_hold_db.len() != LOG_POINTS {
                self.peak_hold_db = self.primary_db.clone();
            } else {
                for (hold, &cur) in self.peak_hold_db.iter_mut().zip(&self.primary_db) {
                    *hold = (*hold - 0.25).max(cur);
                }
            }
        } else {
            self.peak_hold_db.clear();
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
        self.peak_freq.map(|hz| (hz, self.peak_db))
    }

    pub(super) fn displayed_mode(&self) -> Option<i32> {
        (!self.primary_db.is_empty()).then_some(self.mode)
    }
}
