//! Joint stereo phase-locked streaming WSOLA stretcher (`StereoWsola`).

use oxitone_core::OxitoneError;

use super::{
    accumulate_channel, accumulate_norm, build_hann_window, extract_overlap, find_best_candidate,
    validate_ratio,
};

/// Joint stereo streaming WSOLA stretcher. L and R always advance to the same
/// phase-locked candidate index computed from combined normalized L+R overlap
/// cross-correlation, preventing stereo image drift.
pub struct StereoWsola {
    window: usize,
    hop_s: usize,
    search_half: usize,
    coarse_step: usize,
    win: Vec<f32>,
    fifo_l: Vec<f32>,
    fifo_r: Vec<f32>,
    fifo_base: u64,
    ring_l: Vec<f32>,
    ring_r: Vec<f32>,
    norm: Vec<f32>,
    out_l_scratch: Vec<f32>,
    out_r_scratch: Vec<f32>,
    mask: u64,
    next_in: f64,
    next_out: u64,
    written_up_to: u64,
    finalized_up_to: u64,
    next_final: u64,
}

impl StereoWsola {
    /// Allocate all state for `window` and `max_input_block`. Control thread only.
    pub fn new(window: usize, max_input_block: usize) -> Self {
        let window = ((window.max(64) + 3) / 4) * 4;
        let hop_s = window / 4;
        let search_half = window / 8;
        let coarse_step = (window / 1024).max(1);
        let ring_len = (4 * window).next_power_of_two();
        let fifo_cap = max_input_block + 2 * window + 3 * hop_s + 16;
        Self {
            window,
            hop_s,
            search_half,
            coarse_step,
            win: build_hann_window(window),
            fifo_l: Vec::with_capacity(fifo_cap),
            fifo_r: Vec::with_capacity(fifo_cap),
            fifo_base: 0,
            ring_l: vec![0.0; ring_len],
            ring_r: vec![0.0; ring_len],
            norm: vec![0.0; ring_len],
            out_l_scratch: vec![0.0; window],
            out_r_scratch: vec![0.0; window],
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

    pub fn hop_size(&self) -> usize {
        self.hop_s
    }

    pub fn latency_frames(&self) -> u64 {
        (self.window + self.search_half * 2) as u64
    }

    /// Restore initial streaming state without reallocating buffers.
    pub fn reset(&mut self) {
        self.fifo_l.clear();
        self.fifo_r.clear();
        self.fifo_base = 0;
        self.ring_l.fill(0.0);
        self.ring_r.fill(0.0);
        self.norm.fill(0.0);
        self.next_in = 0.0;
        self.next_out = 0;
        self.written_up_to = 0;
        self.finalized_up_to = 0;
        self.next_final = 0;
    }

    /// Minimum absolute input frame index needed to synthesize the next grain.
    pub fn required_input_frames(&self) -> u64 {
        let a = self.next_in.round() as u64;
        a + (self.search_half + self.window) as u64
    }

    /// Total absolute input frames pushed into history.
    pub fn total_fed(&self) -> u64 {
        self.fifo_base + self.fifo_l.len() as u64
    }

    /// Whether enough input frames are buffered to synthesize one grain.
    pub fn can_place_grain(&self) -> bool {
        self.total_fed() >= self.required_input_frames()
    }

    /// Append stereo input frames to the analysis FIFO after dropping obsolete history.
    pub fn push_input(&mut self, in_l: &[f32], in_r: &[f32]) {
        debug_assert_eq!(in_l.len(), in_r.len());
        self.discard_consumed();
        debug_assert!(self.fifo_l.len() + in_l.len() <= self.fifo_l.capacity());
        self.fifo_l.extend_from_slice(in_l);
        self.fifo_r.extend_from_slice(in_r);
    }

    /// Synthesize one grain (`hop_s` frames) at `ratio` and write the newly
    /// finalized frames into `out_l[..hop_s]` and `out_r[..hop_s]`. RT-safe.
    pub fn synthesize_grain(
        &mut self,
        ratio: f64,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<usize, OxitoneError> {
        validate_ratio(ratio)?;
        debug_assert!(self.can_place_grain());
        self.place_window(ratio);
        let avail = (self.finalized_up_to - self.next_final) as usize;
        let take = avail.min(out_l.len()).min(out_r.len());
        for i in 0..take {
            let idx = (self.next_final & self.mask) as usize;
            let n = self.norm[idx];
            if n > 1e-6 {
                out_l[i] = self.ring_l[idx] / n;
                out_r[i] = self.ring_r[idx] / n;
            } else {
                out_l[i] = 0.0;
                out_r[i] = 0.0;
            }
            self.next_final += 1;
        }
        Ok(take)
    }

    fn discard_consumed(&mut self) {
        let min_needed = (self.next_in.round() as u64).saturating_sub(self.search_half as u64);
        if min_needed > self.fifo_base {
            let drop = ((min_needed - self.fifo_base) as usize).min(self.fifo_l.len());
            if drop >= self.hop_s {
                self.fifo_l.drain(..drop);
                self.fifo_r.drain(..drop);
                self.fifo_base += drop as u64;
            }
        }
    }

    fn place_window(&mut self, ratio: f64) {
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
                &self.ring_l,
                &self.norm,
                self.mask,
                s,
                &mut self.out_l_scratch[..overlap],
            );
            extract_overlap(
                &self.ring_r,
                &self.norm,
                self.mask,
                s,
                &mut self.out_r_scratch[..overlap],
            );
            let rel = find_best_candidate(
                &self.out_l_scratch[..overlap],
                &self.out_r_scratch[..overlap],
                &self.fifo_l[lo_idx..hi_idx + overlap],
                &self.fifo_r[lo_idx..hi_idx + overlap],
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
            self.ring_l[idx] = 0.0;
            self.ring_r[idx] = 0.0;
            self.norm[idx] = 0.0;
            n += 1;
        }
        let start_idx = (best_abs - self.fifo_base) as usize;
        accumulate_channel(
            &mut self.ring_l,
            self.mask,
            &self.win,
            s,
            grain0,
            &self.fifo_l[start_idx..start_idx + w],
        );
        accumulate_channel(
            &mut self.ring_r,
            self.mask,
            &self.win,
            s,
            grain0,
            &self.fifo_r[start_idx..start_idx + w],
        );
        accumulate_norm(&mut self.norm, self.mask, &self.win, s, grain0);

        self.written_up_to = end;
        self.next_in += self.hop_s as f64 / ratio;
        self.next_out = s + self.hop_s as u64;
        self.finalized_up_to = self.next_out;
    }
}
