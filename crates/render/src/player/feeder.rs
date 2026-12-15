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
    pre_loop_xfade: bool,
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

        let (region, xfade, pre_loop_xfade) = match loop_region {
            Some((start, end)) if start < end && end <= len => {
                let region_len = end - start;
                let max_region = (region_len / 4).min(region_len.saturating_sub(1)) as usize;
                let want = desired_xfade.min(max_region);
                let post_avail = (len - end) as usize;
                if want == 0 {
                    (Some((start, end)), 0, false)
                } else if post_avail >= want {
                    (Some((start, end)), want, false)
                } else if start >= want as u64 {
                    (Some((start, end)), want, true)
                } else if post_avail > 0 {
                    (Some((start, end)), post_avail, false)
                } else {
                    (Some((start, end)), want.min(64), false)
                }
            }
            _ => (None, 0, false),
        };
        Self {
            sample,
            pos: 0,
            len,
            loop_region: region,
            xfade,
            pre_loop_xfade,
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
        if let Some((start, end)) = self.loop_region {
            if self.looping && self.xfade > 0 {
                if self.pre_loop_xfade {
                    let xfade_u64 = self.xfade as u64;
                    if self.pos >= end - xfade_u64 {
                        let rem = end - self.pos;
                        let lead_in = self.content(chan, start - rem);
                        let p = (xfade_u64 - rem) as f64 / self.xfade as f64;
                        let (g_in, g_out) = self.blend_gains(p);
                        return lead_in * g_in + head * g_out;
                    }
                } else if end >= self.len {
                    // Full-sample loop without post-loop tail or pre-loop lead-in:
                    // C1 raised-cosine boundary taper avoids frozen-sample DC shelves.
                    let taper = self.xfade as u64;
                    if self.pos >= end - taper {
                        let rem = (end - self.pos) as f64;
                        let w = 0.5 - 0.5 * (std::f64::consts::PI * rem / self.xfade as f64).cos();
                        return head * w as f32;
                    }
                }
            }
            if self.xfade_left > 0 {
                let i = self.xfade - self.xfade_left;
                if end < self.len {
                    let tail = self.content(chan, end + i as u64);
                    let (g_head, g_tail) = self.blend_gains(i as f64 / self.xfade as f64);
                    return head * g_head + tail * g_tail;
                } else {
                    let w = 0.5
                        - 0.5 * (std::f64::consts::PI * (i + 1) as f64 / self.xfade as f64).cos();
                    return head * w as f32;
                }
            }
        }
        head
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
                    self.xfade_left = if self.pre_loop_xfade { 0 } else { self.xfade };
                }
            }
        }
    }
}
