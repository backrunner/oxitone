//! Content feeder over a prepared sample with an optional crossfaded loop
//! region (02-domain-spec.md §SampleClip: loop 边界 crossfade). A single
//! cursor feeds both output channels so they never drift apart. Past the
//! content end (without a loop) the feeder emits zeros, which also flushes
//! the resampler/stretcher windows.
//!
//! Loop crossfade strategy: on wrap, the first `xfade` frames of the loop
//! region are blended with the post-loop continuation when available (`end < len`),
//! or smoothed across the boundary from the tail sample (`end == len`) so full-sample
//! loops remain click-free without altering loop length.

use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

use oxitone_core::wire::{FadeCurve, FadeSpec};
use oxitone_samples::PreparedSample;

/// Default maximum loop-boundary crossfade in frames at 48 kHz (~5.33 ms).
pub const MAX_LOOP_XFADE: usize = 256;

pub struct ClipFeeder {
    sample: Arc<PreparedSample>,
    pos: u64,
    len: u64,
    loop_region: Option<(u64, u64)>,
    xfade: usize,
    xfade_left: usize,
    curve: FadeCurve,
    looping: bool,
}

impl ClipFeeder {
    pub fn new(sample: Arc<PreparedSample>, loop_region: Option<(u64, u64)>) -> Self {
        Self::with_crossfade(sample, loop_region, None)
    }

    pub fn with_crossfade(
        sample: Arc<PreparedSample>,
        loop_region: Option<(u64, u64)>,
        crossfade: Option<FadeSpec>,
    ) -> Self {
        let len = sample.frames();
        let target_sr = f64::from(sample.sample_rate.max(1));
        let source_sr = f64::from(sample.metadata.source_sample_rate.max(1));
        let default_xfade =
            ((target_sr * (MAX_LOOP_XFADE as f64 / 48_000.0)).round() as usize).max(16);
        let desired_xfade = match &crossfade {
            Some(spec) if spec.length_frames == 0 => 0,
            Some(spec) => {
                ((spec.length_frames as f64 * (target_sr / source_sr)).round() as usize).max(1)
            }
            None => default_xfade,
        };
        let curve = crossfade
            .as_ref()
            .and_then(|spec| spec.curve)
            .unwrap_or(FadeCurve::Linear);

        let (region, xfade) = match loop_region {
            Some((start, end)) if start < end && end <= len => {
                let region_len = end - start;
                let max_region = (region_len / 4).min(region_len.saturating_sub(1)) as usize;
                let xfade = if end < len {
                    desired_xfade.min(max_region).min((len - end) as usize)
                } else {
                    desired_xfade.min(max_region)
                };
                (Some((start, end)), xfade)
            }
            _ => (None, 0),
        };
        Self {
            sample,
            pos: 0,
            len,
            loop_region: region,
            xfade,
            xfade_left: 0,
            curve,
            looping: region.is_some(),
        }
    }

    /// Back to the initial state (seek flush). Keeps all allocations.
    pub fn reset(&mut self) {
        self.pos = 0;
        self.xfade_left = 0;
        self.looping = self.loop_region.is_some();
    }

    /// Stop looping at the next region boundary (loop `count`/`lastBeat`
    /// reached); playback continues one-shot to the content end.
    pub fn disable_loop(&mut self) {
        self.looping = false;
    }

    pub fn position(&self) -> u64 {
        self.pos
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn is_mid_sample(&self) -> bool {
        self.pos > 0 && (self.pos < self.len || self.looping)
    }

    #[inline]
    fn content(&self, chan: usize, frame: u64) -> f32 {
        self.sample
            .channels
            .get(chan)
            .and_then(|c| c.get(frame as usize))
            .copied()
            .unwrap_or(0.0)
    }

    #[inline]
    fn blend_gains(&self, p: f64) -> (f32, f32) {
        let p = p.clamp(0.0, 1.0);
        match self.curve {
            FadeCurve::Linear => (p as f32, (1.0 - p) as f32),
            FadeCurve::EqualPower => ((p * FRAC_PI_2).sin() as f32, (p * FRAC_PI_2).cos() as f32),
            FadeCurve::Exponential => ((p * p) as f32, ((1.0 - p) * (1.0 - p)) as f32),
        }
    }

    #[inline]
    fn value(&self, chan: usize) -> f32 {
        let head = self.content(chan, self.pos);
        if self.xfade_left > 0 {
            let i = self.xfade - self.xfade_left;
            let tail = self
                .loop_region
                .map(|(_, end)| {
                    if end < self.len {
                        self.content(chan, end + i as u64)
                    } else {
                        self.content(chan, end - 1)
                    }
                })
                .unwrap_or(0.0);
            let (g_head, g_tail) = self.blend_gains(i as f64 / self.xfade as f64);
            head * g_head + tail * g_tail
        } else {
            head
        }
    }

    /// Fill both outputs with `out_l.len()` content frames (mono content
    /// feeds both channels); zeros past the content end. RT-safe.
    pub fn fill(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let right_chan = if self.sample.channels.len() > 1 { 1 } else { 0 };
        for (l, r) in out_l.iter_mut().zip(out_r.iter_mut()) {
            let active = self.pos < self.len || self.looping;
            if active {
                *l = self.value(0);
                *r = self.value(right_chan);
            } else {
                *l = 0.0;
                *r = 0.0;
            }
            if self.xfade_left > 0 {
                self.xfade_left -= 1;
            }
            self.pos += 1;
            if let Some((start, end)) = self.loop_region {
                if self.looping && self.pos >= end {
                    self.pos = start;
                    self.xfade_left = self.xfade;
                }
            }
        }
    }
}
