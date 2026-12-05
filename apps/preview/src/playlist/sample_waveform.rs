//! Downsampled sample waveform peak cache and Playlist `SampleClip` renderer.
use crate::{app::preview::alpha, engine::model::ViewProject, playlist::actions::Clip};
use gpui::*;
use oxitone_render::PreparedSample;
use std::sync::Arc;

const MAX_WAVEFORM_BINS: usize = 1024;

#[derive(Clone, Debug, Default)]
pub struct SampleWaveform {
    pub sample_rate: u32,
    pub frames: usize,
    pub peaks: Vec<(f32, f32)>,
}

impl SampleWaveform {
    pub fn from_prepared(sample: &PreparedSample) -> Self {
        let frames = sample.channels.first().map_or(0, Vec::len);
        if frames == 0 || sample.sample_rate == 0 {
            return Self {
                sample_rate: sample.sample_rate.max(1),
                frames: 0,
                peaks: Vec::new(),
            };
        }
        let bins = frames.min(MAX_WAVEFORM_BINS).max(1);
        let left = &sample.channels[0];
        let right = sample.channels.get(1).unwrap_or(left);
        let mut peaks = Vec::with_capacity(bins);
        for bin in 0..bins {
            let start = bin * frames / bins;
            let end = ((bin + 1) * frames / bins).max(start + 1).min(frames);
            let mut lo = f32::INFINITY;
            let mut hi = f32::NEG_INFINITY;
            for idx in start..end {
                let mid = 0.5 * (left[idx] + right[idx]);
                if mid.is_finite() {
                    lo = lo.min(mid);
                    hi = hi.max(mid);
                }
            }
            if !lo.is_finite() || !hi.is_finite() {
                lo = 0.0;
                hi = 0.0;
            }
            peaks.push((lo.clamp(-1.0, 1.0), hi.clamp(-1.0, 1.0)));
        }
        Self {
            sample_rate: sample.sample_rate,
            frames,
            peaks,
        }
    }

    /// Extract `(min, max)` normalized column peaks for a clip window in source seconds.
    pub fn peaks_for_window(
        &self,
        offset_seconds: f64,
        span_seconds: f64,
        gain_linear: f32,
        looping: bool,
        cols: usize,
    ) -> Vec<(f32, f32)> {
        if self.peaks.is_empty() || self.frames == 0 || cols == 0 {
            return Vec::new();
        }
        let sr = f64::from(self.sample_rate.max(1));
        let start_frame = (offset_seconds.max(0.0) * sr).floor() as usize;
        let window_frames = if span_seconds > 0.0 {
            (span_seconds * sr).round().max(1.0) as usize
        } else {
            self.frames.saturating_sub(start_frame).max(1)
        };
        let n_bins = self.peaks.len();
        (0..cols)
            .map(|c| {
                let raw0 = start_frame + c * window_frames / cols;
                let raw1 = (start_frame + (c + 1) * window_frames / cols).max(raw0 + 1);
                let (f0, f1) = if looping {
                    let s = raw0 % self.frames;
                    let len = (raw1 - raw0).min(self.frames - s).max(1);
                    (s, s + len)
                } else {
                    if raw0 >= self.frames {
                        return (0.0, 0.0);
                    }
                    (raw0, raw1.min(self.frames))
                };
                let b0 = (f0 * n_bins / self.frames).min(n_bins - 1);
                let b1 = ((f1 * n_bins).div_ceil(self.frames))
                    .max(b0 + 1)
                    .min(n_bins);
                let mut lo = 0.0_f32;
                let mut hi = 0.0_f32;
                for &(p_lo, p_hi) in &self.peaks[b0..b1] {
                    lo = lo.min(p_lo);
                    hi = hi.max(p_hi);
                }
                (
                    (lo * gain_linear).clamp(-1.0, 1.0),
                    (hi * gain_linear).clamp(-1.0, 1.0),
                )
            })
            .collect()
    }
}

pub fn view(project: Arc<ViewProject>, clip: Clip, color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |area, _, window, _| {
            let width = f32::from(area.size.width);
            let height = f32::from(area.size.height);
            if width < 6.0 || height < 4.0 {
                return;
            }
            let Some(waveform) = project.sample_waveforms.get(&clip.resource) else {
                return;
            };
            let source_id = clip.id.strip_prefix("playlist-copy-").unwrap_or(&clip.id);
            let spec = project
                .snapshot
                .sample_clips
                .iter()
                .find(|c| c.id == source_id);
            let gain_lin = spec
                .and_then(|c| c.gain)
                .map_or(1.0_f32, |g| (g as f32).clamp(0.0, 2.0));
            let rate = spec.and_then(|c| c.rate).unwrap_or(1.0).max(0.05);
            let looping = spec.is_some_and(|c| c.loop_spec.is_some());
            let span_sec = if matches!(
                spec.and_then(|c| c.tempo_sync),
                Some(
                    oxitone_core::wire::TempoSync::Stretch | oxitone_core::wire::TempoSync::Repitch
                )
            ) {
                waveform.frames as f64 / f64::from(waveform.sample_rate.max(1))
            } else {
                let wall_sec = project
                    .plan
                    .samples
                    .iter()
                    .find(|(id, _, _)| id == source_id)
                    .map_or(0.0, |(_, a, b)| {
                        b.saturating_sub(*a) as f64 / f64::from(project.snapshot.sample_rate.max(1))
                    });
                wall_sec * rate
            };
            let cols = (width as usize).clamp(4, 512);
            let peaks = waveform.peaks_for_window(0.0, span_sec, gain_lin, looping, cols);
            if peaks.is_empty() {
                return;
            }
            let col_w = width / peaks.len() as f32;
            let mid_y = f32::from(area.origin.y) + height * 0.5;
            let half_h = (height * 0.45).max(1.0);
            window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
                for (i, (lo, hi)) in peaks.into_iter().enumerate() {
                    let top = mid_y - hi * half_h;
                    let bot = mid_y - lo * half_h;
                    let bar_h = (bot - top).max(1.0);
                    let x = f32::from(area.origin.x) + i as f32 * col_w;
                    window.paint_quad(fill(
                        Bounds::new(point(px(x), px(top)), size(px(col_w.max(1.0)), px(bar_h))),
                        alpha(color, 0.85),
                    ));
                }
            });
        },
    )
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::SampleWaveform;
    use oxitone_core::wire::SampleFormat;
    use oxitone_render::{ChannelLayoutAction, PreparedSample, SampleMetadata};

    fn dummy_sample(left: Vec<f32>, right: Vec<f32>, sample_rate: u32) -> PreparedSample {
        PreparedSample {
            channels: vec![left, right],
            sample_rate,
            loop_points: None,
            musical_length_beats: None,
            metadata: SampleMetadata {
                sha256: "00".repeat(32),
                format: SampleFormat::Wav,
                source_sample_rate: sample_rate,
                source_channels: 2,
                source_bit_depth: Some(16),
                channel_layout_action: ChannelLayoutAction::Kept,
                decoder: None,
            },
        }
    }

    #[test]
    fn waveform_extracts_midpoint_peaks_and_handles_window_clamping_and_looping() {
        let left = vec![-0.4, 0.8, 0.2, -0.6];
        let right = vec![-0.2, 0.4, 0.0, -0.8];
        let wf = SampleWaveform::from_prepared(&dummy_sample(left, right, 4));
        assert_eq!(wf.frames, 4);
        assert_eq!(wf.peaks.len(), 4);
        assert!((wf.peaks[0].0 - (-0.3)).abs() < 1e-6);
        assert!((wf.peaks[1].1 - 0.6).abs() < 1e-6);

        // Gain scaling clamps to [-1, 1], and past-EOF returns silence when non-looping.
        let one_shot = wf.peaks_for_window(0.0, 2.0, 2.0, false, 4);
        assert_eq!(one_shot.len(), 4);
        assert!((one_shot[0].1 - 1.0).abs() < 1e-6);
        assert_eq!(one_shot[2], (0.0, 0.0));
        assert_eq!(one_shot[3], (0.0, 0.0));

        // Looping wraps back to frame 0 for later columns.
        let looped = wf.peaks_for_window(0.0, 2.0, 1.0, true, 4);
        assert_eq!(looped[2], looped[0]);
        assert_eq!(looped[3], looped[1]);
    }
}
