//! Playlist bar ruler: banded bar numbers, beat ticks, markers, loop brace and transport heads.
use crate::{
    app::preview::{alpha, Preview},
    transport::timeline_grid::{Line, TimelineGrid},
    ui::tokens::{font, radius},
};
use gpui::{prelude::*, *};
use std::rc::Rc;

pub const HEIGHT: f32 = 30.;
const MARKER_TOP: f32 = 15.;

pub fn view(
    this: &Preview,
    grid: Rc<TimelineGrid>,
    width: f32,
    cursor: f32,
    cx: &mut Context<Preview>,
) -> Div {
    let t = this.theme;
    let project = this.project.as_ref().unwrap();
    let zoom = this.zoom;
    let cue = project.beat(this.cue_frame) as f32 * zoom;
    let looped = this
        .loop_enabled
        .then_some((this.loop_start as f32 * zoom, this.loop_end as f32 * zoom));
    let paint_grid = grid.clone();
    let song_end = project.end() as f32 * zoom;
    let mut ruler = div().relative().h(px(HEIGHT)).w(px(width)).child(
        canvas(
            |_, _, _| {},
            // One layer: quads keep paint order and the heads (paths) still draw above them.
            move |bounds, _, window, _| {
                window.paint_layer(bounds, |window| {
                    let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
                    for band in &paint_grid.bands {
                        window.paint_quad(fill(
                            Bounds::new(at(band.x, 0.), size(px(band.width), px(HEIGHT))),
                            alpha(t.text, if t.dark { 0.025 } else { 0.03 }),
                        ));
                    }
                    let past = width - song_end;
                    if past > 0. {
                        let area = Bounds::new(at(song_end, 0.), size(px(past), px(HEIGHT)));
                        window.paint_quad(fill(area, t.out_of_range()));
                        window.paint_quad(fill(area, t.hatch()));
                        window.paint_quad(fill(
                            Bounds::new(at(song_end - 0.5, 0.), size(px(2.), px(HEIGHT))),
                            alpha(t.muted, 0.7),
                        ));
                    }
                    if let Some((start, end)) = looped {
                        let area =
                            Bounds::new(at(start, 0.), size(px((end - start).max(0.)), px(HEIGHT)));
                        window.paint_quad(fill(area, alpha(t.accent, 0.16)));
                        window.paint_quad(fill(
                            Bounds::new(at(start, 0.), size(px((end - start).max(0.)), px(3.))),
                            rgb(t.accent),
                        ));
                    }
                    for line in &paint_grid.lines {
                        let (top, color) = match line.line {
                            Line::Bar { labeled: true, .. } => (0., alpha(t.border_strong, 1.)),
                            Line::Bar { .. } => (HEIGHT - 9., alpha(t.border_strong, 0.8)),
                            Line::Beat => (HEIGHT - 5., alpha(t.border_strong, 0.7)),
                        };
                        window.paint_quad(fill(
                            Bounds::new(at(line.x, top), size(px(1.), px(HEIGHT - top))),
                            color,
                        ));
                    }
                    window.paint_quad(fill(
                        Bounds::new(at(0., HEIGHT - 1.), size(bounds.size.width, px(1.))),
                        rgb(t.border),
                    ));
                    triangle(window, at(cue, HEIGHT - 7.), 5., 6., rgb(t.accent));
                    triangle(window, at(cursor, HEIGHT - 9.), 6., 9., rgb(t.playhead));
                })
            },
        )
        .absolute()
        .size_full(),
    );
    for line in &grid.lines {
        if let Line::Bar {
            number,
            labeled: true,
        } = line.line
        {
            ruler = ruler.child(
                div()
                    .absolute()
                    .left(px(line.x + 4.))
                    .top(px(2.))
                    .font(crate::ui::theme::numeric_font(FontWeight::SEMIBOLD))
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(t.muted))
                    .child(number.to_string()),
            );
        }
    }
    for (index, marker) in project.snapshot.markers.iter().enumerate() {
        let beat = marker.start_beat.to_f64();
        let name = marker
            .name
            .clone()
            .unwrap_or_else(|| format!("Marker {}", index + 1));
        ruler = ruler.child(
            div()
                .id(("marker", index))
                .absolute()
                .left(px(beat as f32 * zoom))
                .top(px(MARKER_TOP - 1.))
                .h(px(13.))
                .max_w(px(160.))
                .pl(px(5.))
                .pr(px(6.))
                .flex()
                .items_center()
                .rounded_r(px(radius::XS + 1.))
                .border_l_2()
                .border_color(rgb(t.gold))
                .bg(alpha(t.gold, if t.dark { 0.2 } else { 0.16 }))
                .text_size(px(font::MICRO))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.text))
                .cursor_pointer()
                .hover(move |s| s.bg(alpha(t.gold, 0.32)))
                .child(div().truncate().child(name))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event, window, cx| {
                        this.workspace_focus.focus(window);
                        this.timeline_click(beat, event);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                ),
        );
    }
    ruler
}

/// Downward-pointing transport head centered on `tip.x`, starting at `tip.y`.
pub fn triangle(window: &mut Window, tip: Point<Pixels>, half: f32, height: f32, color: Rgba) {
    let mut path = PathBuilder::fill();
    path.move_to(tip + point(px(-half), px(0.)));
    path.line_to(tip + point(px(half), px(0.)));
    path.line_to(tip + point(px(0.), px(height)));
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
