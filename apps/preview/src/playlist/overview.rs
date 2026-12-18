//! Compact song overview. A click sets the cue, a drag moves the viewport without
//! seeking. Only accepted placements are cached here, never gesture projections.
use super::{actions::Clip, edit::ResourceKind};
use crate::{
    app::preview::{alpha, Preview},
    workspace::state::Gesture,
};
use gpui::{prelude::*, *};
use std::{cell::Cell, collections::HashMap, sync::Arc};

const ROWS: usize = 8;
const COLUMNS: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
struct CellStyle {
    track: usize,
    automation: bool,
    enabled: bool,
}

pub struct Span {
    row: usize,
    start: usize,
    end: usize,
    style: CellStyle,
}

// Subpixel clips and channels beyond eight rows share bins. A thousand-bar song
// has the same bounded paint cost as a short loop while dragging or playing.
fn summarize(order: &[String], clips: &[Clip], beats: f64) -> Arc<[Span]> {
    let tracks: HashMap<_, _> = order.iter().enumerate().map(|(i, id)| (id, i)).collect();
    let mut bins = [[None::<CellStyle>; COLUMNS]; ROWS];
    let scale = COLUMNS as f64 / beats.max(1.);
    for clip in clips {
        let Some(&track) = tracks.get(&clip.track) else {
            continue;
        };
        if clip.length <= 0. || clip.start >= beats {
            continue;
        }
        let row = track * ROWS.min(order.len()) / order.len();
        let start = (clip.start * scale).floor() as usize;
        let end = ((clip.start + clip.length) * scale).ceil() as usize;
        let style = CellStyle {
            track,
            automation: clip.kind == ResourceKind::Automation,
            enabled: clip.enabled,
        };
        for cell in &mut bins[row][start.min(COLUMNS)..end.min(COLUMNS)] {
            if cell.is_none_or(|other| !other.enabled) {
                *cell = Some(style);
            }
        }
    }
    let mut spans = Vec::new();
    for (row, cells) in bins.into_iter().enumerate() {
        let mut start = 0;
        while start < COLUMNS {
            let mut end = start + 1;
            while end < COLUMNS && cells[end] == cells[start] {
                end += 1;
            }
            if let Some(style) = cells[start] {
                spans.push(Span {
                    row,
                    start,
                    end,
                    style,
                });
            }
            start = end;
        }
    }
    spans.into()
}

pub struct Pan {
    start: f32,
    scale: f32,
    offset: f32,
    target: f32,
    zoom: f32,
    moved: Cell<bool>,
}

impl Pan {
    fn new(x: f32, bounds: Bounds<Pixels>, width: f32, offset: f32, zoom: f32) -> Self {
        let scale = width / f32::from(bounds.size.width).max(1.);
        Self {
            start: x,
            scale,
            offset,
            zoom,
            target: ((x - f32::from(bounds.left())) * scale).clamp(0., width),
            moved: Cell::new(false),
        }
    }

    fn offset_for(&self, x: f32, max: f32) -> f32 {
        (self.offset - (x - self.start) * self.scale).clamp(-max, 0.)
    }

    pub fn move_to(&self, scroll: &ScrollHandle, x: Pixels) {
        if (self.start - f32::from(x)).abs() >= 3. {
            self.moved.set(true);
        }
        if self.moved.get() {
            let value = self.offset_for(f32::from(x), f32::from(scroll.max_offset().x));
            scroll.set_offset(point(px(value), scroll.offset().y));
        }
    }

    pub fn release(self, this: &mut Preview, x: Pixels) {
        let scroll = &this.workspace.arrangement;
        self.move_to(scroll, x);
        if self.moved.get() {
            return;
        }
        let Some(project) = &this.project else { return };
        let beat = f64::from(self.target / self.zoom).min(project.end());
        let half = f32::from(scroll.bounds().size.width) / 2.;
        let offset = (half - self.target).clamp(-f32::from(scroll.max_offset().x), 0.);
        scroll.set_offset(point(px(offset), scroll.offset().y));
        this.seek(beat);
    }
}

pub fn view(this: &Preview, width: f32, viewport: f32, cursor: f32, cx: &Context<Preview>) -> Div {
    let t = this.theme;
    let project = this.project.as_ref().unwrap();
    let order: Vec<_> = this
        .ordered_tracks()
        .into_iter()
        .map(|track| track.id.clone())
        .collect();
    let rows = order.len().clamp(1, ROWS);
    let beats = f64::from(width / this.zoom);
    let spans = project.playlist.overview.get(order.clone(), || {
        summarize(
            &order,
            super::projection::cached(project),
            project.end() + 8.,
        )
    });
    let range = (project.end() + 8.) / beats;
    let left = -f32::from(this.workspace.arrangement.offset().x);
    let area = this.workspace.overview.clone();
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .max_w(px(410.))
                .id("song-overview")
                .h(px(24.))
                .w_full()
                .rounded(px(5.))
                .overflow_hidden()
                .bg(rgb(t.inset))
                .cursor_crosshair()
                .tooltip(move |_, cx| {
                    crate::ui::controls::tip(t, "Click to locate · Drag to scroll", cx)
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        this.workspace_focus.focus(window, cx);
                        let area = this.workspace.overview.get();
                        let scroll = &this.workspace.arrangement;
                        this.workspace.gesture = Some(Gesture::Overview(Pan::new(
                            f32::from(event.position.x),
                            area,
                            width,
                            f32::from(scroll.offset().x),
                            this.zoom,
                        )));
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .child(
                    canvas(
                        move |bounds, _, _| area.set(bounds),
                        move |bounds, _, window, _| {
                            let w = f32::from(bounds.size.width);
                            let h = f32::from(bounds.size.height);
                            if w < 40. || h < 8. {
                                return;
                            }
                            let rect = |x, y, dx, dy| {
                                Bounds::new(
                                    bounds.origin + point(px(x), px(y)),
                                    size(px(dx), px(dy)),
                                )
                            };
                            let step = w * range as f32 / COLUMNS as f32;
                            let row = ((h - 4.) / rows as f32).min(5.);
                            let top = (h - row * rows as f32) / 2.;
                            window.paint_layer(|window| {
                                for span in spans.iter() {
                                    let x = span.start as f32 * step;
                                    let len = ((span.end - span.start) as f32 * step - 1.).max(1.);
                                    let color = if span.style.automation {
                                        t.gold
                                    } else {
                                        t.track(span.style.track)
                                    };
                                    let area = rect(
                                        x,
                                        top + span.row as f32 * row,
                                        len,
                                        (row - 0.7).max(1.),
                                    );
                                    window.paint_quad(fill(
                                        area,
                                        alpha(color, if span.style.enabled { 0.72 } else { 0.28 }),
                                    ));
                                }
                                let start = (left / width * w).clamp(0., w);
                                let end = ((left + viewport) / width * w).clamp(start, w);
                                for (x, len) in [(0., start), (end, w - end)] {
                                    if len > 0. {
                                        window.paint_quad(fill(
                                            rect(x, 0., len, h),
                                            alpha(t.inset, 0.65),
                                        ));
                                    }
                                }
                                window.paint_quad(
                                    outline(
                                        rect(start, 0., (end - start).max(2.), h),
                                        alpha(t.muted, 0.75),
                                        BorderStyle::Solid,
                                    )
                                    .corner_radii(px(4.)),
                                );
                                window.paint_quad(fill(
                                    rect((cursor / width * w).clamp(0., w - 2.), 0., 2., h),
                                    rgb(t.playhead),
                                ));
                            });
                        },
                    )
                    .size_full(),
                ),
        )
}

#[cfg(test)]
#[path = "../../tests/unit/playlist/overview.rs"]
mod tests;
