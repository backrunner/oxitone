use oxitone_core::{wire::MarkerSpec, Beat, OxitoneError};
use oxitone_graph::compile::RenderPlan;
use serde_json::{json, Value};

pub(super) struct Timeline {
    pub start: u64,
    pub end: u64,
    pub rate: u32,
    pub columns: usize,
    /// Absolute sample boundaries, with at most 64 consecutive musical regions.
    pub edges: Vec<u64>,
    pub bars: Vec<u32>,
    pub last_bar: u32,
    pub markers: Vec<(u64, String)>,
}

pub(super) fn bar_at(plan: &RenderPlan, frame: u64) -> Result<u32, OxitoneError> {
    let (mut bar, _) = plan
        .time_signatures
        .beat_to_bar_beat(plan.tempo.frame_to_beat(frame));
    let at = |bar| {
        plan.time_signatures
            .bar_beat_to_beat(bar, Beat::ZERO)
            .map(|b| plan.tempo.beat_to_frame(b))
    };
    if bar > 1 && at(bar)? > frame {
        bar -= 1;
    }
    if bar < u32::MAX && at(bar + 1)? <= frame {
        bar += 1;
    }
    Ok(bar)
}

impl Timeline {
    pub fn new(
        plan: &RenderPlan,
        markers: &[MarkerSpec],
        start: u64,
        end: u64,
    ) -> Result<Self, OxitoneError> {
        let first = bar_at(plan, start)?;
        let last = bar_at(plan, end - 1)?;
        let stride = (u64::from(last) - u64::from(first) + 1).div_ceil(64) as u32;
        let mut edges = vec![start];
        let mut bars = vec![first];
        let mut bar = first;
        while let Some(next) = bar.checked_add(stride).filter(|&b| b <= last) {
            bar = next;
            let frame = plan
                .tempo
                .beat_to_frame(plan.time_signatures.bar_beat_to_beat(bar, Beat::ZERO)?);
            if frame > *edges.last().unwrap() && frame < end {
                edges.push(frame);
                bars.push(bar);
            }
        }
        edges.push(end);
        let mut labels: Vec<_> = markers
            .iter()
            .map(|m| {
                (
                    plan.tempo.beat_to_frame(m.start_beat),
                    m.name.clone().unwrap_or_else(|| m.id.clone()),
                )
            })
            .filter(|(f, _)| *f < end)
            .collect();
        labels.sort_by_key(|(f, _)| *f);
        let first_label = labels
            .partition_point(|(f, _)| *f <= start)
            .saturating_sub(1);
        Ok(Self {
            start,
            end,
            rate: plan.sample_rate,
            columns: (end - start).div_ceil(super::spectrum::HOP as u64).min(512) as usize,
            edges,
            bars,
            last_bar: last,
            markers: labels.split_off(first_label),
        })
    }
    /// Inverse boundaries of floor((frame - start) * columns / length).
    pub fn column_edges(&self) -> Vec<String> {
        let length = u128::from(self.end - self.start);
        (0..=self.columns)
            .map(|i| {
                let offset = (i as u128 * length).div_ceil(self.columns as u128);
                (u128::from(self.start) + offset).to_string()
            })
            .collect()
    }
    pub fn regions(&self, plan: &RenderPlan) -> Result<Vec<Value>, OxitoneError> {
        self.edges
            .windows(2)
            .zip(&self.bars)
            .map(|(edge, &bar)| {
                let downbeat = plan.time_signatures.bar_beat_to_beat(bar, Beat::ZERO)?;
                // Rounding a musical boundary to a sample can put its inverse just before the downbeat.
                let beat = if plan.tempo.beat_to_frame(downbeat) == edge[0] {
                    downbeat
                } else {
                    plan.tempo.frame_to_beat(edge[0])
                };
                Ok(json!({
                    "bar":bar, "startFrame":edge[0].to_string(), "endFrame":edge[1].to_string(),
                    "startBeat":beat, "bpm":plan.tempo.bpm_at_frame(edge[0]),
                    "timeSignature":plan.time_signatures.signature_at(downbeat)
                }))
            })
            .collect()
    }
}
