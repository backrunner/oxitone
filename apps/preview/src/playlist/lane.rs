use crate::{
    app::preview::{alpha, Preview},
    playlist::visible::Visible,
    transport::timeline_grid::{Line, TimelineGrid},
    ui::theme::Theme,
};
use gpui::{prelude::*, *};
use oxitone_core::wire::TrackSpec;
use std::rc::Rc;

pub const ROW: f32 = 50.;

pub fn rows(
    this: &Preview,
    width: f32,
    cursor: f32,
    grid: Rc<TimelineGrid>,
    visible: Visible,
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
    let looped = this
        .loop_enabled
        .then_some((this.loop_start as f32 * zoom, this.loop_end as f32 * zoom));
    let song_end = project.end() as f32 * zoom;
    let tracks = this.ordered_tracks();
    let shown = visible.rows(tracks.len(), ROW);
    let mut by_track =
        crate::playlist::projection::visible_by_track(this, visible, &tracks[shown.clone()]);
    let mut lanes = div()
        .relative()
        .w(px(width))
        .flex()
        .flex_col()
        .child(row_bounds(this, &tracks))
        .child(spacer(shown.start));
    let mut headers = div()
        .absolute()
        .top(offset.y)
        .w_full()
        .flex()
        .flex_col()
        .child(spacer(shown.start));
    for (index, track) in tracks.iter().enumerate().take(shown.end).skip(shown.start) {
        let tint = theme.track(index);
        let lane = div()
            .relative()
            .w(px(width))
            .h(px(ROW))
            .flex_shrink_0()
            .overflow_hidden()
            .bg(rgb(theme.lanes[0]))
            .border_b_1()
            .border_color(rgb(theme.border))
            .child(grid_canvas(theme, grid.clone(), looped, song_end, None));
        let clips = by_track.remove(track.id.as_str()).unwrap_or_default();
        let lane = crate::playlist::clips::view(this, lane, tint, clips, cx)
            .children(crate::generator::ghost::view(this, index, zoom));
        lanes = lanes.child(lane.child(playhead(theme, cursor)));
        headers = headers.child(crate::playlist::channel_header::view(
            track, index, tint, this, cx,
        ));
    }
    lanes = lanes.child(spacer(tracks.len() - shown.end));
    headers = headers.child(spacer(tracks.len() - shown.end));
    // Continue the grid below the last track so the empty area still reads as timeline,
    // using a muted grid so the unused space stays quiet.
    let height = f32::from(this.document.playlist.viewport.get().size.height);
    let used = project.snapshot.tracks.len() as f32 * ROW;
    let rest = (height - used).max(ROW);
    lanes = lanes.child(
        div()
            .relative()
            .flex_shrink_0()
            .h(px(rest))
            .w(px(width))
            .bg(rgb(theme.lanes[1]))
            .child(grid_canvas(theme, grid, looped, song_end, Some(0.5)))
            .when(tracks.is_empty(), |d| {
                d.children(crate::generator::ghost::view(this, 0, zoom))
            })
            .child(playhead(theme, cursor)),
    );
    headers = headers.child(empty_headers(theme, rest, used == 0.));
    (lanes, headers)
}

/// Every Track's lane bounds, including culled rows, so drag targets, marquee selection and
/// drops resolve exactly as if each row had measured itself during layout.
fn row_bounds(this: &Preview, tracks: &[&TrackSpec]) -> impl IntoElement {
    let rows = this.document.playlist.rows.clone();
    let ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
    canvas(
        move |area, _, _| {
            let mut rows = rows.borrow_mut();
            for (index, id) in ids.iter().enumerate() {
                let origin = area.origin + point(px(0.), px(index as f32 * ROW));
                rows.insert(
                    id.clone(),
                    Bounds::new(origin, size(area.size.width, px(ROW))),
                );
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// Stands in for `count` culled rows.
fn spacer(count: usize) -> Div {
    div().flex_shrink_0().h(px(count as f32 * ROW))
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
        .when(no_tracks, |d| {
            d.child(
                theme
                    .empty_state("No tracks yet", "Add a track to start arranging.")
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
        .shadow(vec![BoxShadow {
            color: alpha(theme.playhead, 0.55).into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(7.),
            spread_radius: px(0.),
            inset: false,
        }])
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
        // A layer shares one draw order across the lane's grid quads (kept in paint order),
        // so GPUI does not search earlier overlaps for every line.
        move |bounds, _, window, _| {
            window.paint_layer(|window| {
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
            })
        },
    )
    .absolute()
    .size_full()
}
