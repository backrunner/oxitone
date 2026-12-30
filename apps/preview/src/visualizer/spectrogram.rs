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
    left_db: Vec<f32>,
}

impl SpectrogramState {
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
        for &pair in interleaved.as_chunks::<2>().0 {
            if self.ring.len() == settings.size {
                self.ring.pop_front();
            }
            self.ring.push_back(pair);
            self.pending += 1;
            if self.pending == settings.hop {
                self.pending = 0;
                self.analyze(fft);
                changed = true;
            }
        }
        changed
    }

    fn analyze(&mut self, fft: &mut FftScratch) {
        let Analysis {
            sample_rate,
            size,
            mode,
            ..
        } = self.settings;
        self.primary.clear();
        self.right.clear();
        for &[l, r] in &self.ring {
            match mode {
                1 => self.primary.push((l + r) * 0.5),
                2 => self.primary.push((l - r) * 0.5),
                _ => {
                    self.primary.push(l);
                    self.right.push(r);
                }
            }
        }
        fft.compute_db(&self.primary, size);
        if mode == 0 {
            // Mean per-bin power, prior to pooling. Inverting a channel must not erase stereo energy.
            std::mem::swap(&mut self.left_db, &mut fft.raw_db);
            fft.compute_db(&self.right, size);
            for (r, l) in fft.raw_db.iter_mut().zip(&self.left_db) {
                *r = 10. * ((10_f32.powf(*l * 0.1) + 10_f32.powf(*r * 0.1)) * 0.5).log10();
            }
        }
        let mut column = if self.columns.len() == COLUMNS {
            self.columns.pop_front().unwrap()
        } else {
            Vec::with_capacity(BANDS)
        };
        map_log_spectrum(&fft.raw_db, sample_rate, size, 0., BANDS, &mut column);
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
