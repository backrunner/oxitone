use crate::{
    theme::Theme,
    timeline_grid::{Line, TimelineGrid},
    ui::{alpha, Preview},
};
use gpui::{prelude::*, *};
use std::rc::Rc;

pub const ROW: f32 = 56.;

pub fn rows(
    this: &Preview,
    width: f32,
    cursor: f32,
    grid: Rc<TimelineGrid>,
    cx: &mut Context<Preview>,
) -> (Div, Div) {
    let theme = this.theme;
    let project = this.project.as_ref().unwrap();
    let zoom = this.zoom;
    let offset = this.workspace.arrangement.offset();
    // Bounds are refreshed on every layout pass so a resize or scroll cannot
    // leave stale drag targets behind.
    this.document.playlist.rows.borrow_mut().clear();
    this.document.playlist.controls.borrow_mut().clear();
    let drag = this.document.playlist.drag.as_ref().or_else(|| {
        this.document
            .playlist
            .pending
            .as_ref()
            .filter(|_| this.presentation_active())
    });
    let original = crate::playlist_projection::placements(project);
    let clips = crate::playlist_brush::project(
        this,
        drag.filter(|d| d.moved)
            .and_then(|d| crate::playlist_group::project(this, original.clone(), d))
            .unwrap_or_else(|| crate::playlist_projection::project(original, drag)),
    );
    let looped = this
        .loop_enabled
        .then_some((this.loop_start as f32 * zoom, this.loop_end as f32 * zoom));
    let song_end = project.end() as f32 * zoom;
    let mut lanes = div().w(px(width)).flex().flex_col();
    let mut headers = div().absolute().top(offset.y).w_full().flex().flex_col();
    for (index, track) in this.ordered_tracks().into_iter().enumerate() {
        let tint = theme.track(index);
        let mut lane = div()
            .relative()
            .w(px(width))
            .h(px(ROW))
            .flex_shrink_0()
            .overflow_hidden()
            .bg(rgb(theme.lanes[0]))
            .border_b_1()
            .border_color(rgb(theme.border));
        let bounds = this.document.playlist.rows.clone();
        let track_key = track.id.clone();
        lane = lane
            .child(
                canvas(
                    move |area, _, _| {
                        bounds.borrow_mut().insert(track_key.clone(), area);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(grid_canvas(theme, grid.clone(), looped, song_end, None));
        lane = crate::playlist_clips::view(this, lane, track, tint, &clips, cx);
        lane = lane.child(playhead(theme, cursor));
        lanes = lanes.child(lane);
        headers = headers.child(crate::channel_header::view(track, index, tint, this, cx));
    }
    // Continue the grid below the last track so the empty area still reads as timeline,
    // recessed and hatched like other ranges without content.
    let visible = f32::from(this.document.playlist.viewport.get().size.height);
    let used = project.snapshot.tracks.len() as f32 * ROW;
    let rest = (visible - used).max(ROW);
    lanes = lanes.child(
        div()
            .relative()
            .flex_shrink_0()
            .h(px(rest))
            .w(px(width))
            .bg(rgb(theme.lanes[1]))
            .child(grid_canvas(theme, grid, looped, song_end, Some(0.5)))
            .child(div().absolute().size_full().bg(theme.hatch()))
            .child(playhead(theme, cursor)),
    );
    headers = headers.child(empty_headers(theme, rest, used == 0.));
    (lanes, headers)
}

/// Track-header column below the last track; explains where tracks come from when none exist.
fn empty_headers(theme: Theme, height: f32, no_tracks: bool) -> Div {
    div()
        .relative()
        .h(px(height))
        .flex_shrink_0()
        .bg(rgb(theme.bg))
        .border_r_1()
        .border_color(rgb(theme.border))
        .child(div().absolute().size_full().bg(theme.hatch()))
        .when(no_tracks, |d| {
            d.child(
                theme
                    .empty_state("No tracks yet", "Add one in code with project.addTrack()")
                    .h(px(ROW * 2.)),
            )
        })
}

fn playhead(theme: Theme, cursor: f32) -> Div {
    div()
        .absolute()
        .left(px(cursor))
        .top_0()
        .w(px(1.))
        .h_full()
        .bg(rgb(theme.playhead))
}

/// Bar bands, bar/beat lines, the loop tint and the wash past `song_end` for one lane;
/// `fade` dims the empty area below the last track.
fn grid_canvas(
    t: Theme,
    grid: Rc<TimelineGrid>,
    looped: Option<(f32, f32)>,
    song_end: f32,
    fade: Option<f32>,
) -> impl IntoElement {
    let strength = fade.unwrap_or(1.);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let height = bounds.size.height;
            let at = |x: f32| bounds.origin + point(px(x), px(0.));
            for band in &grid.bands {
                window.paint_quad(fill(
                    Bounds::new(at(band.x), size(px(band.width), height)),
                    alpha(t.text, (if t.dark { 0.022 } else { 0.028 }) * strength),
                ));
            }
            if let Some((start, end)) = looped {
                window.paint_quad(fill(
                    Bounds::new(at(start), size(px((end - start).max(0.)), height)),
                    alpha(t.accent, 0.06 * strength),
                ));
            }
            for line in &grid.lines {
                let opacity = match line.line {
                    Line::Bar { labeled: true, .. } => 0.95,
                    Line::Bar { .. } => 0.6,
                    Line::Beat => 0.4,
                };
                window.paint_quad(fill(
                    Bounds::new(at(line.x), size(px(1.), height)),
                    alpha(t.border, opacity * strength),
                ));
            }
            let past = f32::from(bounds.size.width) - song_end;
            if past > 0. {
                let area = Bounds::new(at(song_end), size(px(past), height));
                window.paint_quad(fill(area, t.out_of_range()));
                if fade.is_none() {
                    window.paint_quad(fill(area, t.hatch()));
                }
                window.paint_quad(fill(
                    Bounds::new(at(song_end - 0.5), size(px(2.), height)),
                    alpha(t.muted, 0.55 * strength),
                ));
            }
        },
    )
    .absolute()
    .size_full()
}
