//! SampleVoice rendering: the RT path (render/pump/feed helpers).

use oxitone_dsp::gain_pan::stereo_balance_gains;
use oxitone_dsp::resample::VarispeedReader;

use super::SampleVoice;

impl SampleVoice {
    /// Render `out_l.len()` frames, accumulating into the outputs.
    /// `chans` is 1 or 2 prepared-sample channels; `zeros` is a
    /// `max_block`-sized zero buffer shared by the instance. RT-safe.
    pub fn render(
        &mut self,
        chans: &[&[f32]],
        zeros: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let mono = chans.len() == 1 || std::ptr::eq(chans[0].as_ptr(), chans[1].as_ptr());
        let frames = out_l.len();
        let produced = if self.drained {
            0
        } else {
            self.pump(chans, zeros, frames, mono)
        };
        let (gl, gr) = stereo_balance_gains(self.pan);
        let gain_l = self.gain * gl;
        let gain_r = self.gain * gr;
        let inv_declick = 1.0 / (self.declick_total + 1) as f32;
        if mono {
            for i in 0..produced {
                let s = self.buf_l[i] * self.amp.next_sample();
                let (mut vl, mut vr) = (s * gain_l, s * gain_r);
                if self.declick_left > 0 {
                    let fade = self.declick_left as f32 * inv_declick;
                    vl = self.carry_l * fade + vl * (1.0 - fade);
                    vr = self.carry_r * fade + vr * (1.0 - fade);
                    self.declick_left -= 1;
                }
                self.last_l = vl;
                self.last_r = vr;
                out_l[i] += vl;
                out_r[i] += vr;
            }
        } else {
            for i in 0..produced {
                let e = self.amp.next_sample();
                let (mut vl, mut vr) = (self.buf_l[i] * e * gain_l, self.buf_r[i] * e * gain_r);
                if self.declick_left > 0 {
                    let fade = self.declick_left as f32 * inv_declick;
                    vl = self.carry_l * fade + vl * (1.0 - fade);
                    vr = self.carry_r * fade + vr * (1.0 - fade);
                    self.declick_left -= 1;
                }
                self.last_l = vl;
                self.last_r = vr;
                out_l[i] += vl;
                out_r[i] += vr;
            }
        }
        // Keep the envelope and steal-declick tail advancing through post-drain frames.
        for i in produced..frames {
            self.amp.next_sample();
            if self.declick_left > 0 {
                let fade = self.declick_left as f32 * inv_declick;
                let (vl, vr) = (self.carry_l * fade, self.carry_r * fade);
                self.declick_left -= 1;
                self.last_l = vl;
                self.last_r = vr;
                out_l[i] += vl;
                out_r[i] += vr;
            } else {
                self.last_l = 0.0;
                self.last_r = 0.0;
            }
        }
    }

    /// Produce up to `n` frames into the scratch buffers (`buf_l`/`buf_r`),
    /// feeding stream frames or post-stream zeros as needed.
    /// When `mono` is true, only `readers[0]` runs into `buf_l`.
    fn pump(&mut self, chans: &[&[f32]], zeros: &[f32], n: usize, mono: bool) -> usize {
        let ch_r = chans.get(1).copied().unwrap_or(chans[0]);
        let len = n.min(self.buf_l.len());
        let feed_cap = self.feed_buf.len().min(zeros.len()).max(1);
        let mut produced = 0usize;
        while produced < len && !self.drained {
            if let Some(k) = self.stream_chunk(feed_cap) {
                let pre_xfade_active = self.pre_loop_xfade
                    && self.loop_region.is_some_and(|(_, end)| {
                        self.stream_pos + k as u64 > end.saturating_sub(self.loop_xfade)
                    });
                let needs_shape = self.reverse
                    || self.xfade_left > 0
                    || pre_xfade_active
                    || (self.end_fade_frames > 0
                        && self.stream_pos + k as u64
                            > self.stream_len.saturating_sub(self.end_fade_frames));
                let (consumed, prod) = if needs_shape {
                    self.fill_shaped(chans[0], k);
                    let rl = self.readers[0]
                        .process(&self.feed_buf[..k], &mut self.buf_l[produced..len]);
                    if !mono {
                        self.fill_shaped(ch_r, k);
                        let rr = self.readers[1]
                            .process(&self.feed_buf[..k], &mut self.buf_r[produced..len]);
                        debug_assert_eq!(rl, rr);
                    }
                    (rl.consumed, rl.produced)
                } else {
                    let start = (self.base + self.stream_pos) as usize;
                    let input = &chans[0][start..start + k];
                    let output = &mut self.buf_l[produced..len];
                    let progress = if mono {
                        self.readers[0].process(input, output)
                    } else {
                        let [left, right] = VarispeedReader::process_stereo(
                            &mut self.readers,
                            [input, &ch_r[start..start + k]],
                            [output, &mut self.buf_r[produced..len]],
                        );
                        debug_assert_eq!(left, right);
                        left
                    };
                    (progress.consumed, progress.produced)
                };
                self.stream_pos += consumed as u64;
                if self.xfade_left > 0 {
                    self.xfade_left = self.xfade_left.saturating_sub(consumed as u64);
                }
                produced += prod;
                if consumed == 0 && prod == 0 {
                    break;
                }
                self.advance_ramp(prod as u32);
                self.check_drained();
            } else {
                // Stream exhausted without a loop: flush the reader window.
                let k = zeros.len();
                let rl = self.readers[0].process(&zeros[..k], &mut self.buf_l[produced..len]);
                if !mono {
                    let rr = self.readers[1].process(&zeros[..k], &mut self.buf_r[produced..len]);
                    debug_assert_eq!(rl, rr);
                }
                produced += rl.produced;
                if rl.consumed == 0 && rl.produced == 0 {
                    break;
                }
                self.check_drained();
            }
        }
        produced
    }

    /// Frames available from the stream before the loop/end boundary;
    /// wraps the loop first. `None` when the stream is exhausted.
    fn stream_chunk(&mut self, max_chunk: usize) -> Option<usize> {
        if let Some((loop_start, loop_end)) = self.loop_region {
            if self.stream_pos >= loop_end {
                self.stream_pos = loop_start;
                if !self.pre_loop_xfade {
                    self.xfade_left = self.loop_xfade;
                }
            }
            let mut n = (loop_end - self.stream_pos).min(max_chunk as u64) as usize;
            if self.xfade_left > 0 {
                n = n.min(self.xfade_left as usize);
            }
            return (n > 0).then_some(n);
        }
        if self.stream_pos >= self.stream_len {
            return None;
        }
        Some(((self.stream_len - self.stream_pos).min(max_chunk as u64)) as usize)
    }

    #[inline]
    fn sample_at(&self, chan: &[f32], stream_coord: u64) -> f32 {
        let idx = if self.reverse {
            (self.base + self.stream_len - 1).saturating_sub(stream_coord) as usize
        } else {
            (self.base + stream_coord) as usize
        };
        chan.get(idx).copied().unwrap_or(0.0)
    }

    /// Populate `feed_buf[..n]` applying reverse order, loop-wrap crossfade,
    /// and/or end-of-sample click-guard fade-out.
    fn fill_shaped(&mut self, chan: &[f32], n: usize) {
        let fade_start = self.stream_len.saturating_sub(self.end_fade_frames);
        let inv_end_fade = if self.end_fade_frames > 0 {
            1.0 / self.end_fade_frames as f32
        } else {
            0.0
        };
        let loop_region = self.loop_region;
        let xfade_total = self.loop_xfade;
        let pre_loop = self.pre_loop_xfade;
        let xfade_left = self.xfade_left;
        let stream_pos = self.stream_pos;
        for i in 0..n {
            let s = stream_pos + i as u64;
            let mut v = self.sample_at(chan, s);
            if pre_loop {
                if let Some((start, end)) = loop_region {
                    let pre_start = end - xfade_total;
                    if s >= pre_start && s < end {
                        let xi = s - pre_start;
                        let lead_in = self.sample_at(chan, start - xfade_total + xi);
                        let p = 0.5
                            - 0.5
                                * (std::f32::consts::PI * (xi + 1) as f32
                                    / (xfade_total + 1) as f32)
                                    .cos();
                        v = v * (1.0 - p) + lead_in * p;
                    }
                }
            } else if xfade_left > i as u64 && xfade_total > 0 {
                let xi = xfade_total - (xfade_left - i as u64);
                let (tail, p) = match loop_region {
                    Some((_, end)) if end + xfade_total <= self.stream_len => (
                        self.sample_at(chan, end + xi),
                        xi as f32 / xfade_total as f32,
                    ),
                    Some((_, end)) if end > 0 => (
                        self.sample_at(chan, end - 1),
                        0.5 - 0.5
                            * (std::f32::consts::PI * (xi + 1) as f32 / (xfade_total + 1) as f32)
                                .cos(),
                    ),
                    _ => (0.0, 1.0),
                };
                v = v * p + tail * (1.0 - p);
            }
            if self.end_fade_frames > 0 && s >= fade_start {
                let g = (self.stream_len - 1 - s) as f32 * inv_end_fade;
                v *= g;
            }
            self.feed_buf[i] = v;
        }
    }

    fn check_drained(&mut self) {
        if self.loop_region.is_none()
            && self.stream_pos >= self.stream_len
            && self.readers[0].position() >= (self.preroll + self.stream_len) as f64
        {
            self.drained = true;
        }
    }
}
