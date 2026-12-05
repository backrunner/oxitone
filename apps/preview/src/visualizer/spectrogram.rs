//! Real-time rolling 2D time × log-frequency waterfall spectrogram state.
use super::fft::{map_log_spectrum, FftScratch};
use super::Params;
use std::collections::VecDeque;

pub(super) const COLUMNS: usize = 96;
pub(super) const BANDS: usize = 64;

#[derive(Default)]
pub struct SpectrogramState {
    ring: VecDeque<[f32; 2]>,
    columns: VecDeque<Vec<f32>>,
    tick_counter: u64,
    sample_rate: f64,
    scratch: Vec<f32>,
    mapped: Vec<f32>,
}

impl SpectrogramState {
    pub fn push(
        &mut self,
        interleaved: &[f32],
        sample_rate: f64,
        fft: &mut FftScratch,
        p: &Params<'_>,
    ) {
        self.sample_rate = sample_rate;
        for frame in interleaved.chunks_exact(2) {
            if self.ring.len() >= 2048 {
                self.ring.pop_front();
            }
            self.ring.push_back([frame[0], frame[1]]);
        }
        let divisor = match p.i("speed", 1) {
            0 => 4,
            2 => 1,
            _ => 2,
        };
        self.tick_counter += 1;
        if self.tick_counter % divisor != 0 {
            return;
        }
        let fft_size = match p.i("resolution", 1) {
            0 => 512,
            2 => 2048,
            _ => 1024,
        };
        let mode = p.i("channelMode", 0);
        self.scratch.clear();
        let start = self.ring.len().saturating_sub(fft_size);
        for &[l, r] in self.ring.iter().skip(start) {
            self.scratch.push(match mode {
                2 => 0.5 * (l - r),
                _ => 0.5 * (l + r),
            });
        }
        fft.compute_db(&self.scratch, fft_size);
        map_log_spectrum(
            &fft.raw_db,
            sample_rate,
            fft_size,
            0.0,
            BANDS,
            &mut self.mapped,
        );
        if self.columns.len() >= COLUMNS {
            self.columns.pop_front();
        }
        self.columns.push_back(self.mapped.clone());
    }

    pub(super) fn columns_cloned(&self) -> Vec<Vec<f32>> {
        self.columns.iter().cloned().collect()
    }
}
