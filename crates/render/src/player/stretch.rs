//! Stereo WSOLA chain for `tempoSync: stretch` (02-domain-spec.md
//! §tempoSync, 03-audio-runtime-spec.md §tempoSync 的运行时规则).
//!
//! Uses joint stereo phase-locked `StereoWsola` (`window_for_sample_rate`) and
//! synthesizes one fixed `hop_s = W / 4` grain at a time on demand so block/hop
//! ratios track baked beat boundaries cleanly with minimal lookahead buffering.

use oxitone_dsp::wsola::{window_for_sample_rate, StereoWsola, MAX_RATIO, MIN_RATIO};

use super::feeder::ClipFeeder;

pub struct StretchStereo {
    wsola: StereoWsola,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    fifo_l: Vec<f32>,
    fifo_r: Vec<f32>,
    fifo_head: usize,
    fifo_len: usize,
    synthesized_frames: u64,
    ratio: f64,
}

impl StretchStereo {
    #[cfg(test)]
    pub fn new(max_block: usize) -> Self {
        Self::with_sample_rate(48_000.0, max_block)
    }

    pub fn with_sample_rate(sample_rate: f64, max_block: usize) -> Self {
        let block = max_block.max(1);
        let window = window_for_sample_rate(sample_rate);
        let wsola = StereoWsola::new(window, block);
        let hop_s = wsola.hop_size();
        let fifo = block + hop_s + 16;
        Self {
            wsola,
            in_l: vec![0.0; block],
            in_r: vec![0.0; block],
            out_l: vec![0.0; hop_s],
            out_r: vec![0.0; hop_s],
            fifo_l: vec![0.0; fifo],
            fifo_r: vec![0.0; fifo],
            fifo_head: 0,
            fifo_len: 0,
            synthesized_frames: 0,
            ratio: 1.0,
        }
    }

    /// Seek flush on the render thread; retain all preallocated buffers.
    pub fn reset(&mut self) {
        self.wsola.reset();
        self.fifo_head = 0;
        self.fifo_len = 0;
        self.synthesized_frames = 0;
        self.ratio = 1.0;
    }

    /// Per-block fallback ratio when `render` is called without a grain-level
    /// beat callback (0.25..=4; validated at compile time).
    pub fn set_ratio(&mut self, ratio: f64) {
        self.ratio = ratio;
    }

    fn fifo_push(&mut self, count: usize) {
        debug_assert!(self.fifo_len + count <= self.fifo_l.len());
        let cap = self.fifo_l.len();
        for i in 0..count {
            let at = (self.fifo_head + self.fifo_len) % cap;
            self.fifo_l[at] = self.out_l[i];
            self.fifo_r[at] = self.out_r[i];
            self.fifo_len += 1;
        }
    }

    /// Render `frames` output frames using the block-level `set_ratio` value. RT-safe.
    pub fn render(
        &mut self,
        feeder: &mut ClipFeeder,
        frames: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let ratio = self.ratio;
        self.render_with_hop_ratio(feeder, frames, out_l, out_r, |_, _| ratio);
    }

    /// Render `frames` output frames, querying `hop_ratio(grain_start_frame, hop_len)`
    /// for each on-demand synthesis grain. RT-safe.
    pub fn render_with_hop_ratio<F>(
        &mut self,
        feeder: &mut ClipFeeder,
        frames: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
        mut hop_ratio: F,
    ) where
        F: FnMut(u64, usize) -> f64,
    {
        let hop_s = self.wsola.hop_size();
        while self.fifo_len < frames {
            while !self.wsola.can_place_grain() {
                let need = (self.wsola.required_input_frames() - self.wsola.total_fed()) as usize;
                let take = need.min(self.in_l.len()).max(1);
                feeder.fill(&mut self.in_l[..take], &mut self.in_r[..take]);
                self.wsola
                    .push_input(&self.in_l[..take], &self.in_r[..take]);
            }
            let ratio = hop_ratio(self.synthesized_frames, hop_s).clamp(MIN_RATIO, MAX_RATIO);
            match self
                .wsola
                .synthesize_grain(ratio, &mut self.out_l, &mut self.out_r)
            {
                Ok(produced) if produced > 0 => {
                    self.synthesized_frames += produced as u64;
                    self.fifo_push(produced);
                }
                _ => break,
            }
        }
        let n = frames.min(self.fifo_len);
        let cap = self.fifo_l.len();
        for (i, slot) in out_l.iter_mut().enumerate().take(frames) {
            *slot = if i < n {
                self.fifo_l[(self.fifo_head + i) % cap]
            } else {
                0.0
            };
        }
        for (i, slot) in out_r.iter_mut().enumerate().take(frames) {
            *slot = if i < n {
                self.fifo_r[(self.fifo_head + i) % cap]
            } else {
                0.0
            };
        }
        self.fifo_head = (self.fifo_head + n) % cap;
        self.fifo_len -= n;
    }
}
