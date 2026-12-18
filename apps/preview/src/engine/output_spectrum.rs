//! Display-thread channel/bus spectrum shared by interested insert editors.
//! Requests expire after each poll. We never read the realtime ring a second time.
use crate::visualizer::fft::{map_log_spectrum, FftScratch};
use std::{cell::Cell, sync::Arc};

const WINDOW: usize = 4096;
const BANDS: usize = 448;
pub const FLOOR: f32 = -96.;

#[derive(Default)]
pub struct OutputSpectrum {
    requested: Cell<Option<f64>>,
    active: Option<Box<Analyzer>>,
}

pub type Curve = Arc<[(f32, f32)]>;

impl OutputSpectrum {
    /// Every consumer sees the same immutable curve for a given audio block.
    pub fn request(&self, sample_rate: f64) -> Option<Curve> {
        self.requested.set(Some(sample_rate));
        self.active
            .as_ref()
            .filter(|analyzer| analyzer.rate == sample_rate)?
            .curve
            .clone()
    }

    pub fn update(&mut self, interleaved: &[f32], playing: bool, discontinuity: bool) {
        if !playing || discontinuity {
            self.active = None;
        }
        let Some(rate) = self.requested.take().filter(|_| playing) else {
            self.active = None;
            return;
        };
        if interleaved.is_empty() {
            return;
        }
        let a = self
            .active
            .get_or_insert_with(|| Box::new(Analyzer::new(rate)));
        if a.rate != rate {
            **a = Analyzer::new(rate);
        }
        a.append(interleaved);
    }
}

struct Analyzer {
    rate: f64,
    channels: [Vec<f32>; 2],
    fft: FftScratch,
    peak: Vec<f32>,
    bands: Vec<f32>,
    curve: Option<Curve>,
}

impl Analyzer {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            channels: std::array::from_fn(|_| Vec::with_capacity(WINDOW)),
            fft: FftScratch::default(),
            peak: vec![FLOOR; WINDOW / 2],
            bands: Vec::with_capacity(BANDS),
            curve: None,
        }
    }

    fn append(&mut self, data: &[f32]) {
        let frames = data.len() / 2;
        let tail = &data[frames.saturating_sub(WINDOW) * 2..];
        for (c, samples) in self.channels.iter_mut().enumerate() {
            let remove = (samples.len() + tail.len() / 2).saturating_sub(WINDOW);
            samples.drain(..remove);
            samples.extend(tail.as_chunks::<2>().0.iter().map(|v| v[c]));
        }
        if self.channels[0].len() != WINDOW {
            return;
        }
        // A stereo peak trace preserves side-only signals (an L+R sum can cancel).
        // Hold the strongest bin with a 48 dB/s release measured in audio time.
        let release = (48. * frames as f64 / self.rate) as f32;
        for db in &mut self.peak {
            *db = (*db - release).max(FLOOR);
        }
        for samples in &self.channels {
            self.fft.compute_db(samples, WINDOW);
            for (peak, db) in self.peak.iter_mut().zip(&self.fft.raw_db) {
                *peak = peak.max(*db);
            }
        }
        map_log_spectrum(&self.peak, self.rate, WINDOW, 0., BANDS, &mut self.bands);
        self.curve = Some(
            self.bands
                .iter()
                .enumerate()
                .map(|(i, db)| (i as f32 / (BANDS - 1) as f32, (db / FLOOR).clamp(0., 1.)))
                .collect(),
        );
    }
}

#[cfg(test)]
#[path = "../../tests/unit/engine/output_spectrum.rs"]
mod tests;
