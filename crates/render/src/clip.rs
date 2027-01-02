//! Sample-clip runtime node: wraps a `SampleClipPlayer` with the clip
//! window gate, tempo-factor/ratio computation from the baked table, the
//! per-clip `tone` tilt filter, and smoothed level/gain/pan (03-audio-
//! runtime-spec.md §Sample player). Loop `until` gating and seek
//! fast-forward live here.

#[path = "clip_tilt.rs"]
mod tilt;
#[path = "clip_timeline.rs"]
mod timeline;

use oxitone_core::wire::TempoSync;
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_graph::compile::SampleClipPlan;
use oxitone_transport::tempo::CompiledTempoMap;

use crate::player::SampleClipPlayer;
use tilt::ClipTilt;
use timeline::{ClipTimeline, GrainClock};

pub struct ClipNode {
    pub player: SampleClipPlayer,
    pub channels: Vec<usize>,
    pub start_frame: u64,
    pub end_frame: u64,
    pub origin_frame: u64,
    pub source_offset_frames: u64,
    /// Loop end gate (clip `loop` count/lastBeat); `u64::MAX` when no loop.
    pub until_frame: u64,
    pub enabled: bool,
    pub tempo_sync: TempoSync,
    pub static_rate: f64,
    /// Physical automation rate (0.25..4), multiplied onto `static_rate`.
    pub automation_rate: f64,
    pub level: OnePoleSmoother,
    pub gain: OnePoleSmoother,
    pub pan: OnePoleSmoother,
    pub tone: OnePoleSmoother,
    initial_tone: f32,
    initial_gain: f32,
    initial_pan: f32,
    tilt: ClipTilt,
    pub content_frames: u64,
    pub unit_beats: f64,
    sample_rate: u32,
    track_tempo: Option<f64>,
    fade_out_samples: usize,
    activated: bool,
}

impl ClipNode {
    pub fn new(plan: &SampleClipPlan, sample_rate: u32, max_block: usize) -> Self {
        let sr = f64::from(sample_rate.max(1));
        let mut level = OnePoleSmoother::new(sr, 20.0);
        level.snap(1.0);
        let mut gain = OnePoleSmoother::new(sr, 20.0);
        gain.snap(plan.gain);
        let mut pan = OnePoleSmoother::new(sr, 20.0);
        pan.snap(plan.pan);
        let initial_tone = plan.initial_tone;
        let mut tone = OnePoleSmoother::new(sr, 5.0);
        tone.snap(initial_tone);
        Self {
            player: SampleClipPlayer::new(plan, sr, max_block),
            channels: plan.channels.clone(),
            start_frame: plan.start_frame,
            end_frame: plan.end_frame,
            origin_frame: plan.origin_frame,
            source_offset_frames: plan.source_offset_frames,
            until_frame: plan.loop_region.map(|l| l.until_frame).unwrap_or(u64::MAX),
            enabled: plan.enabled,
            tempo_sync: plan.tempo_sync,
            static_rate: plan.rate,
            automation_rate: 1.0,
            level,
            gain,
            pan,
            tone,
            initial_tone,
            initial_gain: plan.gain,
            initial_pan: plan.pan,
            tilt: ClipTilt::new(sr, initial_tone),
            content_frames: plan.sample.frames(),
            unit_beats: plan.unit_beats,
            sample_rate,
            track_tempo: plan.track_tempo,
            fade_out_samples: ((sr * 0.0015).round() as usize).max(1),
            activated: false,
        }
    }

    /// Seek flush.
    pub fn reset(&mut self) {
        self.player.reset();
        self.activated = false;
        self.automation_rate = 1.0;
        self.level.snap(1.0);
        self.gain.snap(self.initial_gain);
        self.pan.snap(self.initial_pan);
        self.tone.snap(self.initial_tone);
        self.tilt
            .reset(f64::from(self.sample_rate.max(1)), self.initial_tone);
    }

    fn timeline(&self) -> ClipTimeline {
        ClipTimeline {
            origin_frame: self.origin_frame,
            source_offset: self.source_offset_frames,
            start_frame: self.start_frame,
        }
    }

    fn grain_clock<'a>(&self, tempo: &'a CompiledTempoMap) -> GrainClock<'a> {
        GrainClock {
            timeline: self.timeline(),
            tempo,
            track_tempo: self.track_tempo,
            sample_rate: self.sample_rate,
            unit_beats: self.unit_beats,
            content_frames: self.content_frames,
        }
    }

    /// Playback rate over `frames` clip frames from `rel`.
    fn control_rate(&self, rel: u64, frames: u64, tempo: &CompiledTempoMap) -> f64 {
        match self.tempo_sync {
            TempoSync::Repitch => {
                let count = frames.max(1) as f64;
                let beats = self.track_tempo.map_or_else(
                    || self.timeline().beats(rel, frames, tempo),
                    |bpm| count * bpm / (60.0 * f64::from(self.sample_rate)),
                );
                self.static_rate
                    * self.automation_rate
                    * (self.content_frames.max(1) as f64 / self.unit_beats.max(1e-9))
                    * beats
                    / count
            }
            _ => self.static_rate * self.automation_rate,
        }
    }

    fn stretch_ratio(&self, bpm: f64) -> f64 {
        let bpm = self.track_tempo.unwrap_or(bpm);
        self.unit_beats * 60.0 * f64::from(self.sample_rate)
            / (self.content_frames.max(1) as f64 * bpm.max(1e-9))
    }

    /// Prepare the player for `frames` clip frames from `rel`.
    fn set_tempo(&mut self, rel: u64, frames: u64, tempo: &CompiledTempoMap) {
        let bpm = tempo.bpm_at_frame(self.timeline().project_frame(rel));
        self.player.set_rate(self.control_rate(rel, frames, tempo));
        self.player.set_ratio(self.stretch_ratio(bpm));
    }

    /// Fast-forward `offset` clip-timeline frames without emitting audio
    /// (seek landing mid-clip), honoring `until_frame` at its exact frame.
    fn fast_forward(&mut self, offset: u64, tempo: &CompiledTempoMap) {
        let max_block = self.player.max_block().max(1);
        let until = self
            .until_frame
            .saturating_sub(self.start_frame)
            .saturating_add(self.source_offset_frames);
        let clock = self.grain_clock(tempo);
        let mut done = 0_u64;
        while done < offset {
            if done >= until {
                self.player.disable_loop();
            }
            let avail = if done < until {
                (until - done).min(offset - done)
            } else {
                offset - done
            };
            let n = (avail as usize).min(max_block) as u64;
            self.set_tempo(done, n, tempo);
            self.player
                .skip_chunk_with_hop_ratio(n as usize, |rel, hop| clock.ratio(rel, hop));
            done += n;
        }
    }

    fn render_subwindow(
        &mut self,
        win_start: u64,
        win_end: u64,
        cur: u64,
        tempo: &CompiledTempoMap,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let rel = self.source_offset_frames + (win_start - self.start_frame);
        self.set_tempo(rel, win_end - win_start, tempo);
        let n = (win_end - win_start) as usize;
        let offset = (win_start - cur) as usize;
        let clock = self.grain_clock(tempo);
        self.player.render_with_hop_ratio(
            n,
            &mut out_l[offset..offset + n],
            &mut out_r[offset..offset + n],
            |rel, hop| clock.ratio(rel, hop),
        );
    }

    /// Render the intersection of `[cur, cur + frames)` with the clip window
    /// into `out_l`/`out_r` (full-block overwrite; silence outside the
    /// window). Returns whether the window intersected the block.
    pub fn render(
        &mut self,
        cur: u64,
        frames: usize,
        tempo: &CompiledTempoMap,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> bool {
        out_l.fill(0.0);
        out_r.fill(0.0);
        if !self.enabled || self.channels.is_empty() {
            return false;
        }
        let win_start = self.start_frame.max(cur);
        let win_end = self.end_frame.min(cur + frames as u64);
        if win_start >= win_end {
            return false;
        }
        if !self.activated {
            self.activated = true;
            let skip = self.source_offset_frames + win_start.saturating_sub(self.start_frame);
            if skip > 0 {
                self.fast_forward(skip, tempo);
            }
        }
        if win_start < self.until_frame && win_end > self.until_frame {
            let mid = self.until_frame;
            self.render_subwindow(win_start, mid, cur, tempo, out_l, out_r);
            self.player.disable_loop();
            self.render_subwindow(mid, win_end, cur, tempo, out_l, out_r);
        } else {
            if win_start >= self.until_frame {
                self.player.disable_loop();
            }
            self.render_subwindow(win_start, win_end, cur, tempo, out_l, out_r);
        }

        if self.tempo_sync == TempoSync::Off && self.end_frame > self.start_frame {
            let clip_len = self.end_frame - self.start_frame;
            let fade_len = (self.fade_out_samples as u64).min(clip_len);
            let fade_start = self.end_frame - fade_len;
            if win_end > fade_start && fade_len > 0 {
                let s = win_start.max(fade_start);
                for frame in s..win_end {
                    let g = (self.end_frame - frame) as f32 / fade_len as f32;
                    let idx = (frame - cur) as usize;
                    out_l[idx] *= g;
                    out_r[idx] *= g;
                }
            }
        }
        true
    }

    /// Apply the per-clip tone tilt filter in place with 5 ms smoothed shelf gain
    /// so live `tone` automation never zipper-clicks or drops filter state. RT-safe.
    pub fn apply_tone(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        self.tilt
            .process(&mut self.tone, f64::from(self.sample_rate), out_l, out_r);
    }
}
