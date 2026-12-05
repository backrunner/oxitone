//! One cached preview per Pattern, shared by every clip that places it. Notes become per-pitch
//! intervals in Pattern-local beats, with coarser levels for zoomed-out views, so drawing a clip
//! costs what is visible rather than notes × repeats.
use crate::engine::model::ViewProject;

/// Level 1 closes gaps under this many beats; each further level doubles it.
const FINEST_GAP: f64 = 1. / 64.;

#[derive(Debug, Default, PartialEq)]
pub struct PatternPreview {
    /// Pattern length; clips repeat the Pattern every `length` local beats.
    pub length: f64,
    /// How far note ends reach past `length` into the next repeat.
    pub overhang: f64,
    /// Pitch span used to scale rows to the clip height.
    pub span: f32,
    pub rows: Vec<PreviewRow>,
}

#[derive(Debug, PartialEq)]
pub struct PreviewRow {
    /// Distance below the highest pitch as a fraction of `span`.
    pub row: f32,
    /// Sorted, disjoint `[start, end)` intervals. Level 0 only joins overlapping notes;
    /// level `k` also closes gaps under `FINEST_GAP * 2^(k-1)`.
    levels: Vec<Vec<(f64, f64)>>,
}

impl PatternPreview {
    pub fn of(project: &ViewProject, id: &str) -> Self {
        let patterns = &project.snapshot.patterns;
        let Some(pattern) = patterns.iter().find(|p| p.id == id) else {
            return Self::default();
        };
        // Parts layer their leaf Patterns over the same span.
        let notes: Vec<_> = match &pattern.parts {
            Some(parts) => parts
                .iter()
                .filter_map(|part| patterns.iter().find(|p| p.id == part.pattern_id))
                .flat_map(|p| p.notes.iter())
                .collect(),
            None => pattern.notes.iter().collect(),
        };
        Self::build(
            pattern.length_beats.to_f64(),
            notes.iter().map(|n| {
                let start = n.start.to_f64();
                (n.pitch, start, start + n.duration.to_f64())
            }),
        )
    }

    pub fn build(length: f64, notes: impl Iterator<Item = (u8, f64, f64)>) -> Self {
        let mut notes: Vec<_> = notes.collect();
        let low = notes.iter().map(|n| n.0).min().unwrap_or(60);
        let high = notes.iter().map(|n| n.0).max().unwrap_or(72);
        let span = f32::from((high - low).max(12));
        let overhang = notes.iter().fold(0_f64, |m, n| m.max(n.2 - length));
        notes.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
        let rows = notes
            .chunk_by(|a, b| a.0 == b.0)
            .map(|same| {
                let mut levels = vec![merge(same.iter().map(|n| (n.1, n.2.max(n.1))), 0.)];
                let mut gap = FINEST_GAP;
                while levels.last().unwrap().len() > 1 && gap < length {
                    levels.push(merge(levels.last().unwrap().iter().copied(), gap));
                    gap *= 2.;
                }
                PreviewRow {
                    row: f32::from(high - same[0].0) / span,
                    levels,
                }
            })
            .collect();
        Self {
            length,
            overhang,
            span,
            rows,
        }
    }

    /// Coarsest level whose closed gaps stay under `max_gap` beats.
    pub fn level(max_gap: f64) -> usize {
        let mut level = 0;
        while level < 30 && FINEST_GAP * f64::from(1_u32 << level) <= max_gap {
            level += 1;
        }
        level
    }
}

impl PreviewRow {
    /// Intervals at `level` (or the row's coarsest) that overlap `[from, to)`.
    pub fn intervals(&self, level: usize, from: f64, to: f64) -> &[(f64, f64)] {
        let all = &self.levels[level.min(self.levels.len() - 1)];
        let first = all.partition_point(|&(_, end)| end <= from);
        let last = first + all[first..].partition_point(|&(start, _)| start < to);
        &all[first..last]
    }

    pub fn first_start(&self) -> f64 {
        self.levels[0].first().map_or(0., |i| i.0)
    }
}

/// Joins sorted intervals that overlap or sit closer than `gap`; at 0, touching ones stay apart.
fn merge(intervals: impl Iterator<Item = (f64, f64)>, gap: f64) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (start, end) in intervals {
        match out.last_mut() {
            Some(last) if start < last.1 + gap => last.1 = last.1.max(end),
            _ => out.push((start, end)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::PatternPreview;

    fn preview() -> PatternPreview {
        // Two legato notes, an overlapping pair, a short one and a long tail past the length.
        let notes = [
            (60, 0., 1.),
            (60, 1., 2.),
            (64, 0., 0.75),
            (64, 0.5, 1.25),
            (64, 2.01, 2.02),
            (72, 3., 5.),
        ];
        PatternPreview::build(4., notes.into_iter())
    }

    #[test]
    fn rows_run_from_the_highest_pitch_and_keep_legato_notes_apart() {
        let p = preview();
        assert_eq!(p.span, 12.);
        assert_eq!(p.overhang, 1.);
        let rows: Vec<_> = p.rows.iter().map(|r| r.row).collect();
        assert_eq!(rows, vec![0., 8. / 12., 1.]);
        assert_eq!(p.rows[2].intervals(0, 0., 4.), &[(0., 1.), (1., 2.)]);
        assert_eq!(p.rows[1].intervals(0, 0., 4.), &[(0., 1.25), (2.01, 2.02)]);
    }

    #[test]
    fn coarser_levels_close_small_gaps_and_queries_clip_to_the_window() {
        let p = preview();
        assert_eq!(PatternPreview::level(0.001), 0);
        assert_eq!(PatternPreview::level(1. / 64.), 1);
        let coarse = PatternPreview::level(1.);
        assert_eq!(p.rows[2].intervals(coarse, 0., 4.), &[(0., 2.)]);
        assert_eq!(p.rows[1].intervals(coarse, 0., 4.), &[(0., 2.02)]);
        assert_eq!(p.rows[2].intervals(0, 1., 1.5), &[(1., 2.)]);
        assert_eq!(p.rows[0].intervals(0, 4.5, 6.), &[(3., 5.)]);
        assert!(p.rows[0].intervals(0, 5., 6.).is_empty());
    }
}
