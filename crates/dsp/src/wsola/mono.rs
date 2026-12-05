//! Mono streaming WSOLA stretcher (`Wsola`).

use oxitone_core::OxitoneError;

use crate::resample::Processed;

use super::{
    accumulate_channel, accumulate_norm, build_hann_window, extract_overlap, find_best_candidate,
    validate_ratio,
};

/// Mono streaming WSOLA stretcher with fixed synthesis hop `W / 4`.
pub struct Wsola {
    window: usize,
    hop_s: usize,
    search_half: usize,
    coarse_step: usize,
    ratio: f64,
    win: Vec<f32>,
    fifo: Vec<f32>,
    fifo_base: u64,
    ring: Vec<f32>,
    norm: Vec<f32>,
    out_scratch: Vec<f32>,
    mask: u64,
    next_in: f64,
    next_out: u64,
    written_up_to: u64,
    finalized_up_to: u64,
    next_final: u64,
}

impl Wsola {
    /// Allocate all state for the given analysis window. Control thread.
    pub fn new(window: usize, max_input_block: usize) -> Self {
        let window = ((window.max(64) + 3) / 4) * 4;
        let hop_s = window / 4;
        let search_half = window / 8;
        let coarse_step = (window / 1024).max(1);
        let ring_len = (4 * window).next_power_of_two();
        Self {
            window,
            hop_s,
            search_half,
            coarse_step,
            ratio: 1.0,
            win: build_hann_window(window),
            fifo: Vec::with_capacity(max_input_block + 2 * window + 3 * hop_s + 16),
            fifo_base: 0,
            ring: vec![0.0; ring_len],
            norm: vec![0.0; ring_len],
            out_scratch: vec![0.0; window],
            mask: ring_len as u64 - 1,
            next_in: 0.0,
            next_out: 0,
            written_up_to: 0,
            finalized_up_to: 0,
            next_final: 0,
        }
    }

    pub fn window_size(&self) -> usize {
        self.window
    }

    /// Restore initial streaming state without allocating or releasing buffers.
    pub fn reset(&mut self) {
        self.ratio = 1.0;
        self.fifo.clear();
        self.fifo_base = 0;
        self.ring.fill(0.0);
        self.norm.fill(0.0);
        self.next_in = 0.0;
        self.next_out = 0;
        self.written_up_to = 0;
        self.finalized_up_to = 0;
        self.next_final = 0;
    }

    /// Frames of input consumed internally before synthesis begins.
    pub fn latency_frames(&self) -> u64 {
        (self.window + self.search_half * 2) as u64
    }

    /// Push `input`, produce up to `output.len()` stretched frames at
    /// `ratio` (output/input duration). Errors with `SampleStretchRange`
    /// outside `0.25..=4.0`. RT-safe on the Ok path.
    pub fn process(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        ratio: f64,
    ) -> Result<Processed, OxitoneError> {
        validate_ratio(ratio)?;
        self.ratio = ratio;
        self.discard_consumed();
        debug_assert!(self.fifo.len() + input.len() <= self.fifo.capacity());
        self.fifo.extend_from_slice(input);

        let mut produced = 0;
        loop {
            while produced < output.len() && self.next_final < self.finalized_up_to {
                let idx = (self.next_final & self.mask) as usize;
                let n = self.norm[idx];
                output[produced] = if n > 1e-6 { self.ring[idx] / n } else { 0.0 };
                self.next_final += 1;
                produced += 1;
            }
            if produced == output.len() {
                break;
            }
            let a = self.next_in.round() as u64;
            if a + (self.search_half + self.window) as u64 > self.fifo_base + self.fifo.len() as u64
            {
                break;
            }
            self.place_window();
        }
        Ok(Processed {
            consumed: input.len(),
            produced,
        })
    }

    fn discard_consumed(&mut self) {
        let min_needed = (self.next_in.round() as u64).saturating_sub(self.search_half as u64);
        if min_needed > self.fifo_base {
            let drop = ((min_needed - self.fifo_base) as usize).min(self.fifo.len());
            if drop >= self.hop_s {
                self.fifo.drain(..drop);
                self.fifo_base += drop as u64;
            }
        }
    }

    fn place_window(&mut self) {
        let w = self.window;
        let s = self.next_out;
        let grain0 = s == 0;
        let a = self.next_in.round() as u64;
        let overlap = self.written_up_to.saturating_sub(s) as usize;

        let best_abs = if grain0 || overlap < 16 {
            a
        } else {
            let lo = a
                .saturating_sub(self.search_half as u64)
                .max(self.fifo_base);
            let hi = a + self.search_half as u64;
            let lo_idx = (lo - self.fifo_base) as usize;
            let hi_idx = (hi - self.fifo_base) as usize;
            extract_overlap(
                &self.ring,
                &self.norm,
                self.mask,
                s,
                &mut self.out_scratch[..overlap],
            );
            let rel = find_best_candidate(
                &self.out_scratch[..overlap],
                &[],
                &self.fifo[lo_idx..hi_idx + overlap],
                &[],
                overlap,
                (a - lo) as usize,
                hi_idx - lo_idx,
                self.coarse_step,
            );
            lo + rel as u64
        };

        let end = s + w as u64;
        let mut n = self.written_up_to;
        while n < end {
            let idx = (n & self.mask) as usize;
            self.ring[idx] = 0.0;
            self.norm[idx] = 0.0;
            n += 1;
        }
        let start_idx = (best_abs - self.fifo_base) as usize;
        accumulate_channel(
            &mut self.ring,
            self.mask,
            &self.win,
            s,
            grain0,
            &self.fifo[start_idx..start_idx + w],
        );
        accumulate_norm(&mut self.norm, self.mask, &self.win, s, grain0);

        self.written_up_to = end;
        self.next_in += self.hop_s as f64 / self.ratio;
        self.next_out = s + self.hop_s as u64;
        self.finalized_up_to = self.next_out;
    }
}
