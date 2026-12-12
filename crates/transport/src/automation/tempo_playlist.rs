//! Playlist tempo automation evaluation and seconds->beat horizon integration.
//!
//! Aligns with FL Studio Playlist tempo clips:
//! - Before the first active clip: project `tempoMap`.
//! - Inside an active clip `[start, end)`: clip-local curve starting at its source offset.
//! - In gaps between clips and after the last clip: hold the preceding clip's terminal BPM.

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{
    AutomationClipSpec, AutomationLaneSpec, AutomationSourceSpec, TempoCurve, TempoSegment,
};

use crate::tempo::{CompiledTempoMap, TempoMap};

use super::bake::{
    ensure_transport_invariant, normalized_to_bpm, TEMPO_BAKE_GRID_BEAT, TEMPO_BAKE_MAX_SEGMENTS,
};
use super::lane_time::LaneTime;
use super::{CompiledAutomation, EvalContext};

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;

#[derive(Debug, Clone)]
struct TempoClipSpan {
    start: f64,
    end: f64,
    offset: f64,
    hold_bpm: f64,
}

/// Evaluates FL-style Playlist tempo automation clips over a fallback `tempoMap`.
pub struct PlaylistTempoEval {
    base_tempo: CompiledTempoMap,
    base_segments: Vec<TempoSegment>,
    evaluator: CompiledAutomation,
    time: LaneTime,
    ctx: EvalContext,
    spans: Vec<TempoClipSpan>,
}

impl PlaylistTempoEval {
    pub fn new(
        base_map: &[TempoSegment],
        lane: &AutomationLaneSpec,
        active_clips: &[&AutomationClipSpec],
        sample_rate: u32,
        project_seed: u64,
    ) -> Result<Self, OxitoneError> {
        ensure_transport_invariant(&lane.source)?;
        let base_tempo = TempoMap::compile(base_map, sample_rate.max(1))?;
        let evaluator = CompiledAutomation::compile(&lane.source, project_seed)?;
        let time = LaneTime::new(Some(lane))?;
        let ctx = EvalContext::default();

        let mut sorted: Vec<&AutomationClipSpec> = active_clips.to_vec();
        oxitone_core::sort::stable_sort_by(&mut sorted, |a, b| {
            a.start_beat
                .to_f64()
                .total_cmp(&b.start_beat.to_f64())
                .then_with(|| a.id.cmp(&b.id))
        });

        let mut spans = Vec::with_capacity(sorted.len());
        for clip in sorted {
            let start = clip.start_beat.to_f64();
            let dur = clip
                .duration_beats
                .ok_or_else(|| {
                    OxitoneError::new(codes::INVALID_PROJECT, "tempo clip requires durationBeats")
                })?
                .to_f64();
            let end = start + dur;
            let offset = clip.source_offset_beats.map_or(0.0, |b| b.to_f64());
            let hold_bpm = normalized_to_bpm(evaluator.value_at(time.map(offset + dur), &ctx));
            spans.push(TempoClipSpan {
                start,
                end,
                offset,
                hold_bpm,
            });
        }

        Ok(Self {
            base_tempo,
            base_segments: base_map.to_vec(),
            evaluator,
            time,
            ctx,
            spans,
        })
    }

    pub fn has_active_clips(&self) -> bool {
        !self.spans.is_empty()
    }

    pub fn bpm_at(&self, beat: f64) -> f64 {
        let Some(first) = self.spans.first() else {
            return self.base_tempo.bpm_at_beat(beat);
        };
        if beat < first.start {
            return self.base_tempo.bpm_at_beat(beat);
        }
        let idx = self.spans.partition_point(|s| s.start <= beat) - 1;
        let span = &self.spans[idx];
        if beat < span.end {
            let local = self.time.map((beat - span.start) + span.offset);
            normalized_to_bpm(self.evaluator.value_at(local, &self.ctx))
        } else {
            span.hold_bpm
        }
    }

    pub fn boundaries(&self, end_beat: f64) -> Result<Vec<f64>, OxitoneError> {
        let mut points = Vec::new();
        let clip_anchor = self
            .spans
            .first()
            .map_or(end_beat, |s| s.start.min(end_beat));
        for seg in &self.base_segments {
            let b = seg.start_beat.to_f64();
            if b > 0.0 && b <= clip_anchor {
                points.push(b);
            }
        }
        for (i, seg) in self.base_segments.iter().enumerate() {
            if seg.curve == Some(TempoCurve::Step) {
                if let Some(next) = self.base_segments.get(i + 1) {
                    let nb = next.start_beat.to_f64();
                    if nb <= clip_anchor {
                        points.push(nb);
                    }
                }
            }
        }
        for span in &self.spans {
            if span.start > end_beat {
                break;
            }
            points.push(span.start);
            let local_horizon = (end_beat - span.start).min(span.end - span.start);
            if local_horizon > 0.0 {
                for local_b in
                    self.time
                        .boundaries(&self.evaluator, span.offset + local_horizon, &self.ctx)?
                {
                    if local_b <= span.offset {
                        continue;
                    }
                    let abs_b = span.start + (local_b - span.offset);
                    if abs_b <= end_beat && abs_b < span.end {
                        points.push(abs_b);
                    }
                }
            }
            if span.end <= end_beat {
                points.push(span.end);
            }
            if points.len() > TEMPO_BAKE_MAX_SEGMENTS {
                return Err(OxitoneError::with_path(
                    codes::TEMPO_MAP_COMPLEXITY,
                    "playlist tempo boundaries exceed the segment budget",
                    "$.automation",
                ));
            }
        }
        Ok(points)
    }
}

/// Unified evaluator for baking either a Global or Playlist tempo lane.
pub enum TempoCurveSource {
    Global {
        evaluator: CompiledAutomation,
        time: LaneTime,
        ctx: EvalContext,
    },
    Playlist(PlaylistTempoEval),
}

impl TempoCurveSource {
    pub fn from_global(
        lane: Option<&AutomationLaneSpec>,
        source: &AutomationSourceSpec,
        project_seed: u64,
    ) -> Result<Self, OxitoneError> {
        ensure_transport_invariant(source)?;
        Ok(Self::Global {
            evaluator: CompiledAutomation::compile(source, project_seed)?,
            time: LaneTime::new(lane)?,
            ctx: EvalContext::default(),
        })
    }

    pub fn from_playlist(
        base_map: &[TempoSegment],
        lane: &AutomationLaneSpec,
        active_clips: &[&AutomationClipSpec],
        sample_rate: u32,
        project_seed: u64,
    ) -> Result<Self, OxitoneError> {
        Ok(Self::Playlist(PlaylistTempoEval::new(
            base_map,
            lane,
            active_clips,
            sample_rate,
            project_seed,
        )?))
    }

    pub fn bpm_at(&self, beat: f64) -> f64 {
        match self {
            Self::Global {
                evaluator,
                time,
                ctx,
            } => normalized_to_bpm(evaluator.value_at(time.map(beat), ctx)),
            Self::Playlist(playlist) => playlist.bpm_at(beat),
        }
    }

    pub(super) fn boundaries(&self, end_beat: f64) -> Result<Vec<f64>, OxitoneError> {
        match self {
            Self::Global {
                evaluator,
                time,
                ctx,
            } => time.boundaries(evaluator, end_beat, ctx),
            Self::Playlist(playlist) => playlist.boundaries(end_beat),
        }
    }
}

/// Integrate `seconds` forward starting at `start_beat` under `bpm_at` on the
/// 1/64-beat bake grid without assuming worst-case 999 BPM.
pub fn beat_horizon_for_seconds<F>(
    start_beat: f64,
    seconds: f64,
    bpm_at: F,
) -> Result<f64, OxitoneError>
where
    F: Fn(f64) -> f64,
{
    if !seconds.is_finite() || seconds < 0.0 || !start_beat.is_finite() || start_beat < 0.0 {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            "horizon query inputs must be finite and >= 0",
        ));
    }
    if seconds == 0.0 {
        return Ok(start_beat);
    }
    let db = TEMPO_BAKE_GRID_BEAT;
    let mut b = start_beat;
    let mut remaining = seconds;
    let mut steps = 0usize;
    let mut bpm0 = bpm_at(b).clamp(MIN_BPM, MAX_BPM);
    while remaining > 0.0 {
        let b_next = b + db;
        let bpm1 = bpm_at(b_next).clamp(MIN_BPM, MAX_BPM);
        let dt = if (bpm1 - bpm0).abs() < 1e-6 {
            60.0 * db / bpm0
        } else {
            60.0 * db * (bpm1 / bpm0).ln() / (bpm1 - bpm0)
        };
        if dt >= remaining {
            return Ok(b + db * (remaining / dt));
        }
        remaining -= dt;
        b = b_next;
        bpm0 = bpm1;
        steps += 1;
        if steps > TEMPO_BAKE_MAX_SEGMENTS {
            return Err(OxitoneError::with_path(
                codes::TEMPO_MAP_COMPLEXITY,
                "tempo bake horizon exceeds the segment budget",
                "$.automation",
            ));
        }
    }
    Ok(b)
}
