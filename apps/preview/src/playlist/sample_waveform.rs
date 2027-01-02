//! Downsampled sample waveform peak cache and Playlist `SampleClip` renderer.
use crate::{app::preview::alpha, engine::model::ViewProject, playlist::actions::Clip};
use gpui::*;
use oxitone_core::Beat;
use oxitone_render::PreparedSample;
use std::sync::{Arc, Weak};

const MAX_WAVEFORM_BINS: usize = 1024;

/// Loop bounds and release point in prepared sample frames, before wrapping.
#[derive(Clone, Copy)]
struct WaveformLoop {
    start: usize,
    end: usize,
    until: usize,
}

impl WaveformLoop {
    fn wrap(self, frame: usize) -> usize {
        if frame < self.end {
            frame
        } else {
            self.start + (frame - self.start) % (self.end - self.start)
        }
    }

    /// A column can straddle the wrap and the release. Visit a complete loop at most once.
    fn spans(self, from: usize, to: usize, mut visit: impl FnMut(usize, usize)) {
        if from < self.until {
            let first = self.wrap(from);
            let length = to.min(self.until) - from;
            let head = length.min(self.end - first);
            visit(first, first + head);
            if length > head {
                visit(
                    self.start,
                    self.start + (length - head).min(self.end - self.start),
                );
            }
        }
        if to > self.until {
            let after = self.wrap(self.until);
            visit(
                after.saturating_add(from.saturating_sub(self.until)),
                after.saturating_add(to - self.until),
            );
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SampleWaveform {
    pub sample_rate: u32,
    pub frames: usize,
    pub peaks: Vec<(f32, f32)>,
    source: Weak<PreparedSample>,
}

impl SampleWaveform {
    /// Reuse the exact prepared segment across unrelated document edits. A weak reference
    /// identifies resampled or edited replacements without retaining any PCM from the UI.
    pub fn project(sample: &Arc<PreparedSample>, previous: Option<&Arc<Self>>) -> Arc<Self> {
        if let Some(wave) = previous.filter(|w| w.source.as_ptr() == Arc::as_ptr(sample)) {
            return wave.clone();
        }
        Arc::new(Self::from_prepared(sample))
    }

    pub fn overview(&self, columns: usize) -> Vec<(f32, f32)> {
        self.peaks_for_window(0., 0., 1., None, |u| u, columns.min(512))
    }

    fn from_prepared(sample: &Arc<PreparedSample>) -> Self {
        let frames = sample.channels.first().map_or(0, Vec::len);
        if frames == 0 || sample.sample_rate == 0 {
            return Self {
                sample_rate: sample.sample_rate.max(1),
                frames: 0,
                peaks: Vec::new(),
                source: Arc::downgrade(sample),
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
            source: Arc::downgrade(sample),
        }
    }

    /// Extract `(min, max)` normalized column peaks for a clip window in source seconds.
    /// `elapsed` maps a fraction of the clip's width to the fraction of the window played by then.
    fn peaks_for_window(
        &self,
        offset_seconds: f64,
        span_seconds: f64,
        gain_linear: f32,
        region: Option<WaveformLoop>,
        elapsed: impl Fn(f64) -> f64,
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
        let frame_at = |col: usize| {
            let played = elapsed(col as f64 / cols as f64) * window_frames as f64;
            // Keep columns that fall on a source frame from rounding down to the one before.
            start_frame.saturating_add((played + 1e-6) as usize)
        };
        (0..cols)
            .map(|c| {
                let raw0 = frame_at(c);
                let raw1 = frame_at(c + 1).max(raw0.saturating_add(1));
                let mut lo = 0.0_f32;
                let mut hi = 0.0_f32;
                let mut visit = |from: usize, to: usize| {
                    if from >= self.frames || from >= to {
                        return;
                    }
                    let b0 = from * n_bins / self.frames;
                    let b1 = (to.min(self.frames) * n_bins).div_ceil(self.frames);
                    for &(p_lo, p_hi) in &self.peaks[b0..b1] {
                        lo = lo.min(p_lo);
                        hi = hi.max(p_hi);
                    }
                };
                match region {
                    Some(region) => region.spans(raw0, raw1, visit),
                    None => visit(raw0, raw1),
                }
                (
                    (lo * gain_linear).clamp(-1.0, 1.0),
                    (hi * gain_linear).clamp(-1.0, 1.0),
                )
            })
            .collect()
    }
}

/// The Playlist is drawn in beats. Synced content advances with them, while native-speed audio
/// and Tracks with their own tempo advance with time, so their waveform bends with the tempo.
fn elapsed_fraction<'a>(
    project: &'a ViewProject,
    clip: &'a Clip,
    synced: bool,
) -> impl Fn(f64) -> f64 + 'a {
    let tempo = &project.plan.tempo;
    let seconds =
        |beat: f64| tempo.beat_to_seconds(Beat::from_f64(beat.max(0.)).unwrap_or(Beat::ZERO));
    let own_tempo = project
        .snapshot
        .tracks
        .iter()
        .any(|t| t.id == clip.track && t.tempo.is_some());
    let from = seconds(clip.start);
    let span = seconds(clip.start + clip.length) - from;
    let timed = !tempo.is_constant() && (!synced || own_tempo) && span > 0.;
    move |u| {
        if timed {
            (seconds(clip.start + u * clip.length) - from) / span
        } else {
            u
        }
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
            let seconds = waveform.frames as f64 / f64::from(waveform.sample_rate.max(1));
            let sample_window = project.plan.samples.get(source_id);
            let synced = matches!(
                spec.and_then(|c| c.tempo_sync),
                Some(
                    oxitone_core::wire::TempoSync::Stretch | oxitone_core::wire::TempoSync::Repitch
                )
            );
            let (offset_sec, span_sec) = match sample_window {
                None => (0., seconds),
                Some(window) if synced => {
                    let per_beat = seconds * rate / window.unit_beats.max(1e-9);
                    (
                        clip.source_offset * per_beat,
                        window.duration_beats * per_beat,
                    )
                }
                Some(window) => {
                    let per_frame = rate / f64::from(project.snapshot.sample_rate.max(1));
                    (
                        window.offset_frames as f64 * per_frame,
                        window.end.saturating_sub(window.start) as f64 * per_frame,
                    )
                }
            };
            let region = sample_window.and_then(|window| {
                let region = window.loop_region?;
                let elapsed = if synced {
                    let local = |frame| project.global_to_local(&clip.track, project.beat(frame));
                    (local(region.until_frame) - local(window.start)).max(0.) * seconds * rate
                        / window.unit_beats.max(1e-9)
                } else {
                    region.until_frame.saturating_sub(window.start) as f64 * rate
                        / f64::from(project.snapshot.sample_rate.max(1))
                };
                Some(WaveformLoop {
                    start: region.start_frame as usize,
                    end: region.end_frame as usize,
                    until: ((offset_sec + elapsed) * f64::from(waveform.sample_rate)).round()
                        as usize,
                })
            });
            let cols = (width as usize).clamp(4, 512);
            let elapsed = elapsed_fraction(&project, &clip, synced);
            let peaks =
                waveform.peaks_for_window(offset_sec, span_sec, gain_lin, region, elapsed, cols);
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
#[path = "../../tests/unit/playlist/sample_waveform.rs"]
mod tests;
