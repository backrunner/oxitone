//! Presentation-only placements. Moving and pending items use the ordinary content renderer.
use crate::{
    app::preview::Preview,
    engine::model::ViewProject,
    playlist::actions::Clip,
    playlist::edit::{Drag, DragMode, ResourceKind},
    playlist::visible::Visible,
};
use std::collections::HashMap;

pub fn placements(project: &ViewProject) -> Vec<Clip> {
    cached(project).to_vec()
}

pub(super) fn cached(project: &ViewProject) -> &[Clip] {
    project.playlist.placements.get_or_init(|| collect(project))
}

/// Items each Track lane paints this frame, keyed by Track. Culling follows the drag and
/// brush projection so moved and copied items keep their source identity; without one, only
/// visible placements are copied out of the revision cache.
pub fn visible_by_track<'a>(
    this: &Preview,
    visible: Visible,
    tracks: &[&'a oxitone_core::wire::TrackSpec],
) -> HashMap<&'a str, Vec<Clip>> {
    let view = this.project.as_ref().unwrap();
    let zoom = this.zoom;
    let shown = |c: &Clip| {
        let start = c.start as f32 * zoom;
        visible.spans(start, start + c.length as f32 * zoom)
    };
    let drag = this.document.playlist.drag.as_ref().or_else(|| {
        this.document
            .playlist
            .pending
            .as_ref()
            .filter(|_| this.presentation_active())
    });
    let mut by_track: HashMap<_, _> = tracks.iter().map(|t| (t.id.as_str(), Vec::new())).collect();
    if drag.is_some_and(|d| d.moved) || this.document.playlist.brush.is_some() {
        let original = placements(view);
        let moved = drag
            .filter(|d| d.moved)
            .and_then(|d| crate::playlist::group::project(this, original.clone(), d))
            .unwrap_or_else(|| project_with_tempo(view, original, drag));
        for clip in crate::playlist::brush::project(this, moved)
            .into_iter()
            .filter(shown)
        {
            if let Some(lane) = by_track.get_mut(clip.track.as_str()) {
                lane.push(clip);
            }
        }
    } else {
        // Only clone strings and clip metadata for lanes we actually build.
        for clip in cached(view).iter().filter(|c| shown(c)) {
            if let Some(lane) = by_track.get_mut(clip.track.as_str()) {
                lane.push(clip.clone());
            }
        }
    }
    by_track
}

fn collect(project: &ViewProject) -> Vec<Clip> {
    let mut clips: Vec<_> = project
        .snapshot
        .pattern_clips
        .iter()
        .map(|c| {
            let (start, end) = project.clip_bounds(c);
            Clip {
                kind: ResourceKind::Pattern,
                id: c.id.clone(),
                resource: c.pattern_id.clone(),
                track: c.track_id.clone(),
                start,
                source_offset: c.source_offset_beats.map_or(0., |b| b.to_f64()),
                length: end - start,
                enabled: c.enabled != Some(false),
            }
        })
        .collect();
    clips.extend(project.snapshot.sample_clips.iter().filter_map(|c| {
        let sample = project.plan.samples.get(&c.id)?;
        let start = project.beat(sample.start);
        Some(Clip {
            kind: ResourceKind::Sample,
            id: c.id.clone(),
            resource: c.sample_id.clone(),
            track: c.track_id.clone(),
            start,
            source_offset: c.source_offset_beats.map_or(0., |b| b.to_f64()),
            length: project.beat(sample.end) - start,
            enabled: c.enabled != Some(false),
        })
    }));
    clips.extend(
        project
            .snapshot
            .automation_clips
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .map(|c| Clip {
                kind: ResourceKind::Automation,
                id: c.id.clone(),
                resource: c.lane_id.clone(),
                track: c.track_id.clone(),
                start: c.start_beat.to_f64(),
                source_offset: c.source_offset_beats.map_or(0., |b| b.to_f64()),
                length: c.duration_beats.map_or(4., |b| b.to_f64()),
                enabled: c.enabled != Some(false),
            }),
    );
    clips
}

/// A move replaces its original; copy retains it. Invalid drops keep the source visible.
pub fn project(clips: Vec<Clip>, drag: Option<&Drag>) -> Vec<Clip> {
    project_inner(None, clips, drag)
}

/// Tempo-aware projection adjusting `TempoSync::Off` sample clip beat widths across tempo maps.
pub fn project_with_tempo(view: &ViewProject, clips: Vec<Clip>, drag: Option<&Drag>) -> Vec<Clip> {
    project_inner(Some(view), clips, drag)
}

pub fn sample_beat_length_at(
    view: &ViewProject,
    clip_id: &str,
    track_id: &str,
    start_beat: f64,
    fallback: f64,
) -> f64 {
    let source_id = clip_id.strip_prefix("playlist-copy-").unwrap_or(clip_id);
    let Some(spec) = view
        .snapshot
        .sample_clips
        .iter()
        .find(|c| c.id == source_id)
    else {
        return fallback;
    };
    if !matches!(
        spec.tempo_sync,
        None | Some(oxitone_core::wire::TempoSync::Off)
    ) {
        return fallback;
    }
    if view
        .snapshot
        .tracks
        .iter()
        .find(|t| t.id == track_id)
        .is_some_and(|t| t.tempo.is_some())
    {
        return fallback;
    }
    let Some(sample) = view.plan.samples.get(source_id) else {
        return fallback;
    };
    let sr = f64::from(view.snapshot.sample_rate.max(1));
    let dur_sec = sample.end.saturating_sub(sample.start) as f64 / sr;
    let start_b =
        oxitone_core::Beat::from_f64(start_beat.max(0.0)).unwrap_or(oxitone_core::Beat::ZERO);
    let start_sec = view.plan.tempo.beat_to_seconds(start_b);
    let end_beat = view
        .plan
        .tempo
        .seconds_to_beat(start_sec + dur_sec)
        .to_f64();
    (end_beat - start_beat).max(1.0 / 960.0)
}

fn project_inner(
    view: Option<&ViewProject>,
    mut clips: Vec<Clip>,
    drag: Option<&Drag>,
) -> Vec<Clip> {
    let Some(drag) = drag.filter(|d| d.moved) else {
        return clips;
    };
    let Some((track, start)) = &drag.target else {
        return clips;
    };
    let original = drag
        .clip
        .as_ref()
        .and_then(|(id, _)| clips.iter().position(|c| &c.id == id));
    let projected_len = if drag.mode != DragMode::Resize && drag.kind == ResourceKind::Sample {
        match (view, drag.clip.as_ref()) {
            (Some(v), Some((clip_id, _))) => {
                sample_beat_length_at(v, clip_id, track, *start, drag.length)
            }
            _ => drag.length,
        }
    } else {
        drag.length
    };
    let mut live = original.map(|i| clips[i].clone()).unwrap_or_else(|| Clip {
        kind: drag.kind,
        id: "playlist-insertion".into(),
        resource: drag.resource.clone(),
        track: track.clone(),
        start: *start,
        source_offset: 0.,
        length: projected_len,
        enabled: true,
    });
    live.track = track.clone();
    live.start = *start;
    live.length = projected_len;
    if let Some(index) = original {
        if drag.mode != DragMode::Copy {
            clips.remove(index);
        } else {
            live.id = format!("playlist-copy-{}", live.id);
        }
    }
    // Last in paint order, so the item under the pointer remains visible over overlaps.
    clips.push(live);
    clips
}
