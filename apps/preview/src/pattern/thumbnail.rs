//! Paints a PatternClip's notes from its Pattern's shared preview. Only repeats inside the
//! visible part of the clip are walked, at a detail level matched to the zoom, so a clip costs
//! roughly its visible pixels however long the Pattern or the loop is.
use crate::{
    engine::model::ViewProject, pattern::preview::PatternPreview, playlist::actions::Clip,
};
use gpui::{prelude::*, *};
use std::sync::Arc;

/// Gaps that would render narrower than this are closed by a coarser preview level.
const MERGE_PX: f64 = 0.25;
/// Narrowest painted bar; neighbours that overlap once widened paint as one quad.
const MIN_BAR: f32 = 1.5;
/// Pattern repeat boundaries are marked once a repeat is at least this wide.
const LOOP_MARK_PX: f64 = 16.;

pub fn view(project: Arc<ViewProject>, clip: Clip, tint: u32) -> impl IntoElement {
    let preview = project.playlist.patterns.get(clip.resource.clone(), || {
        Arc::new(PatternPreview::of(&project, &clip.resource))
    });
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let visible = bounds.intersect(&window.content_mask().bounds);
            if visible.size.width <= px(0.) || preview.length <= 0. {
                return;
            }
            let clock = project.track_clock(&clip.track);
            let width = f32::from(bounds.size.width);
            let extent = clip.length.max(1e-9);
            // The whole clip span maps onto the canvas width, as the clip itself does.
            let global =
                |x: Pixels| clip.start + f64::from(f32::from(x - bounds.origin.x) / width) * extent;
            let from = clock.to_local(global(visible.left()));
            let to = clock.to_local(global(visible.right()));
            let place = Placement {
                x: |local: f64| ((clock.to_global(local) - clip.start) / extent) as f32 * width,
                local: (
                    clock.to_local(clip.start),
                    clock.to_local(clip.start + clip.length),
                ),
                window: (from, to),
                scale: f64::from(f32::from(visible.size.width)) / (to - from).max(1e-9),
            };
            let height = f32::from(bounds.size.height);
            let bar = ((height - 2.) / (preview.span + 1.)).clamp(2., 4.);
            let rows = (height - bar - 2.).max(1.);
            // One layer gives every bar the same draw order, so GPUI skips its per-quad
            // overlap search; same-color bars look identical in any order.
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                window.paint_layer(bounds, |window| {
                    // Where the Pattern loops, under the notes (quads keep paint order).
                    loop_marks(preview.length, &place, |x| {
                        let at = bounds.origin + point(px(x), px(0.));
                        let line = Bounds::new(at, size(px(1.), bounds.size.height));
                        window.paint_quad(fill(line, crate::app::preview::alpha(tint, 0.3)));
                    });
                    for row in &preview.rows {
                        let y = px(1. + row.row * rows);
                        spans(&preview, row, &place, |left, right| {
                            let at = bounds.origin + point(px(left), y);
                            let quad =
                                fill(Bounds::new(at, size(px(right - left), px(bar))), rgb(tint));
                            window.paint_quad(quad.corner_radii(px(1.)));
                        });
                    }
                });
            });
        },
    )
    .size_full()
}

/// Where a clip's Track-local beats land: `x` maps a local beat to canvas pixels, `local` is
/// the clip's span, `window` its visible part and `scale` pixels per local beat there.
struct Placement<X: Fn(f64) -> f32> {
    x: X,
    local: (f64, f64),
    window: (f64, f64),
    scale: f64,
}

/// Canvas x of each Pattern repeat boundary inside the visible part of the clip.
fn loop_marks<X: Fn(f64) -> f32>(length: f64, place: &Placement<X>, mut mark: impl FnMut(f32)) {
    if length * place.scale < LOOP_MARK_PX {
        return;
    }
    let (start, end) = place.local;
    let (from, to) = place.window;
    let mut at = start + ((from - start) / length).ceil().max(1.) * length;
    while at < end && at <= to {
        mark((place.x)(at));
        at += length;
    }
}

/// Pixel spans of one preview row, merged where widened bars overlap, left to right.
fn spans<X: Fn(f64) -> f32>(
    preview: &PatternPreview,
    row: &crate::pattern::preview::PreviewRow,
    place: &Placement<X>,
    mut paint: impl FnMut(f32, f32),
) {
    let (start, end) = place.local;
    let (from, to) = place.window;
    let length = preview.length;
    let mut run: Option<(f32, f32)> = None;
    let mut push = |left: f32, right: f32| match &mut run {
        Some((_, last)) if left <= *last => *last = last.max(right),
        _ => {
            if let Some((a, b)) = run.replace((left, right)) {
                paint(a, b);
            }
        }
    };
    if length * place.scale < f64::from(MIN_BAR) {
        // Each repeat is narrower than one bar, so its bars overlap the next repeat's.
        let left = (place.x)(start + row.first_start());
        push(left, ((place.x)(end) - 0.5).max(left + MIN_BAR));
    } else {
        let level = PatternPreview::level(MERGE_PX / place.scale);
        // Earlier repeats can still reach into the window through notes past the length.
        let first = ((from - preview.overhang - start) / length).floor().max(0.) as u64;
        let last = ((to.min(end) - start) / length).ceil().max(0.) as u64;
        for repeat in first..last {
            let offset = start + repeat as f64 * length;
            for &(a, b) in row.intervals(level, from - offset, to - offset) {
                if offset + a >= end {
                    break;
                }
                let left = (place.x)(offset + a);
                let right = (place.x)((offset + b).min(end));
                push(left, left + (right - left - 0.5).max(MIN_BAR));
            }
        }
    }
    if let Some((a, b)) = run {
        paint(a, b);
    }
}

#[cfg(test)]
mod tests {
    use super::{loop_marks, spans, PatternPreview, Placement};

    fn painted(preview: &PatternPreview, scale: f64, local: (f64, f64)) -> Vec<Vec<(f32, f32)>> {
        let place = Placement {
            x: move |beat: f64| (beat * scale) as f32,
            local,
            window: local,
            scale,
        };
        let rows = preview.rows.iter().map(|row| {
            let mut out = Vec::new();
            spans(preview, row, &place, |a, b| out.push((a, b)));
            out
        });
        rows.collect()
    }

    #[test]
    fn repeats_follow_the_pattern_length_and_stop_at_the_clip_end() {
        let preview = PatternPreview::build(2., [(60, 0., 1.), (64, 1.5, 3.)].into_iter());
        // 10 px per beat, clip of 5 beats: repeats at 0, 2 and 4 (cut at 5).
        let rows = painted(&preview, 10., (0., 5.));
        assert_eq!(rows[0], vec![(15., 29.5), (35., 49.5)]);
        assert_eq!(rows[1], vec![(0., 9.5), (20., 29.5), (40., 49.5)]);
    }

    #[test]
    fn loop_marks_sit_on_visible_repeat_boundaries_when_repeats_are_wide() {
        let marks = |scale: f64, window: (f64, f64)| {
            let place = Placement {
                x: move |beat: f64| (beat * scale) as f32,
                local: (0., 5.),
                window,
                scale,
            };
            let mut out = Vec::new();
            loop_marks(2., &place, |x| out.push(x));
            out
        };
        assert_eq!(marks(10., (0., 5.)), vec![20., 40.]);
        assert_eq!(marks(10., (2.5, 5.)), vec![40.]);
        assert!(marks(5., (0., 5.)).is_empty());
    }

    #[test]
    fn dense_zoomed_out_rows_merge_into_few_bars() {
        let notes = (0..64).map(|i| (60, f64::from(i) / 16., f64::from(i) / 16. + 0.05));
        let preview = PatternPreview::build(4., notes);
        // 1024 notes at 2 px/beat: one bar per repeat; repeats keep their sub-pixel gap.
        let rows = painted(&preview, 2., (0., 64.));
        assert_eq!(rows[0].len(), 16);
        assert_eq!(rows[0][1].0, 8.);
        // Repeats narrower than a bar read as one continuous bar per row.
        let tiny = PatternPreview::build(1., [(60, 0.5, 0.6)].into_iter());
        assert_eq!(painted(&tiny, 1., (0., 400.)), vec![vec![(0.5, 399.5)]]);
    }
}
