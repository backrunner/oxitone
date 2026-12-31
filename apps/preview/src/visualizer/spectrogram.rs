//! Fixed hops on the insert timebase keep the waterfall stable across uneven UI updates.
use super::{
    fft::{map_log_spectrum, FftScratch},
    Params,
};
use std::collections::VecDeque;

pub(super) const COLUMNS: usize = 160;
pub(super) const BANDS: usize = 128;

#[derive(PartialEq, Default, Clone, Copy)]
pub(super) struct Analysis {
    pub sample_rate: f64,
    pub mode: i32,
    pub hop: usize,
    pub size: usize,
}

impl Analysis {
    pub fn new(sample_rate: f64, p: &Params<'_>) -> Self {
        let millis = match p.i("speed", 1) {
            0 => 80.,
            2 => 20.,
            _ => 40.,
        };
        let size = match p.i("resolution", 1) {
            0 => 512,
            2 => 2048,
            _ => 1024,
        };
        Self {
            sample_rate,
            mode: p.i("channelMode", 0),
            hop: (sample_rate * millis / 1000.).round().max(1.) as usize,
            size,
        }
    }

    pub fn span(self) -> f32 {
        (self.hop * COLUMNS) as f32 / self.sample_rate as f32
    }
}

#[derive(Default)]
pub struct SpectrogramState {
    settings: Analysis,
    ring: VecDeque<[f32; 2]>,
    pub(super) columns: VecDeque<Vec<f32>>,
    pub(super) texture: super::spectrogram_view::Texture,
    pending: usize,
    primary: Vec<f32>,
    right: Vec<f32>,
    column_peaks: Vec<f32>,
}

impl SpectrogramState {
    pub(super) fn restart_window(&mut self) {
        self.ring.clear();
        self.pending = 0;
        self.column_peaks.fill(-180.);
    }

    /// Returns whether any visible column changed, including a settings reset.
    pub fn push(
        &mut self,
        interleaved: &[f32],
        sample_rate: f64,
        fft: &mut FftScratch,
        p: &Params<'_>,
    ) -> bool {
        let settings = Analysis::new(sample_rate, p);
        let mut changed = self.settings != settings;
        if changed {
            *self = Self {
                settings,
                ..Self::default()
            };
        }
        // Sample every part of slow columns, even when a column spans many FFTs.
        // Equal subdivisions keep consecutive Hann centers at most half a window apart.
        let windows = settings.hop.div_ceil(settings.size / 2);
        for &pair in interleaved.as_chunks::<2>().0 {
            if self.ring.len() == settings.size {
                self.ring.pop_front();
            }
            self.ring.push_back(pair);
            self.pending += 1;
            if self.pending * windows / settings.hop != (self.pending - 1) * windows / settings.hop
            {
                self.analyze(fft);
            }
            if self.pending == settings.hop {
                self.pending = 0;
                self.finish_column();
                changed = true;
            }
        }
        changed
    }

    fn analyze(&mut self, fft: &mut FftScratch) {
        let Analysis { size, mode, .. } = self.settings;
        self.primary.clear();
        self.right.clear();
        for &[l, r] in &self.ring {
            match mode {
                1 => self.primary.push(l * 0.5 + r * 0.5),
                2 => self.primary.push(l * 0.5 - r * 0.5),
                _ => {
                    self.primary.push(l);
                    self.right.push(r);
                }
            }
        }
        if mode == 0 {
            fft.stereo_db(&self.primary, &self.right, size);
        } else {
            fft.compute_db(&self.primary, size);
        }
        self.column_peaks.resize(size / 2, -180.);
        for (peak, &bin) in self.column_peaks.iter_mut().zip(&fft.raw_db) {
            *peak = peak.max(bin);
        }
    }

    fn finish_column(&mut self) {
        let Analysis {
            sample_rate, size, ..
        } = self.settings;
        let mut column = if self.columns.len() == COLUMNS {
            self.columns.pop_front().unwrap()
        } else {
            Vec::with_capacity(BANDS)
        };
        map_log_spectrum(
            &self.column_peaks,
            sample_rate,
            size,
            0.,
            BANDS,
            &mut column,
        );
        self.column_peaks.fill(-180.);
        self.columns.push_back(column);
        self.texture.invalidate();
    }

    pub(super) fn has_full_signal(&self) -> bool {
        self.columns.len() == COLUMNS && self.columns.iter().all(|c| c.iter().any(|db| *db > -84.))
    }

    pub(super) fn settings(&self) -> Option<Analysis> {
        (!self.columns.is_empty()).then_some(self.settings)
    }

    pub(super) fn probe(&self, u: f32, v: f32) -> Option<(usize, usize, f32)> {
        let col = ((u * COLUMNS as f32) as usize).min(COLUMNS - 1);
        let band = BANDS - 1 - ((v * BANDS as f32) as usize).min(BANDS - 1);
        let i = col.checked_sub(COLUMNS - self.columns.len())?;
        Some((col, band, self.columns[i][band]))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/visualizer/spectrogram.rs"]
mod tests;
