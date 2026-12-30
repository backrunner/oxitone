//! Navigation smoke for a disposable Glass Harbor copy in the relocated desktop app.
use crate::{app::preview::Preview, capture::pointer::dispatch};
use gpui::*;
use std::path::Path;

#[derive(Default)]
pub struct Smoke {
    cue: u64,
    start: Pixels,
    at: Point<Pixels>,
    original_zoom: f32,
    pub(super) complete: bool,
}

impl Smoke {
    pub fn new() -> Option<Self> {
        (std::env::var("OXITONE_PREVIEW_CAPTURE_LAYOUT").as_deref() == Ok("explore"))
            .then(Self::default)
    }

    pub fn step(&mut self, tick: usize, view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
        let down = |position| {
            dispatch(
                window,
                PlatformInput::MouseDown(MouseDownEvent {
                    position,
                    click_count: 1,
                    ..Default::default()
                }),
                cx,
            )
        };
        let up = |position| {
            dispatch(
                window,
                PlatformInput::MouseUp(MouseUpEvent {
                    position,
                    click_count: 1,
                    ..Default::default()
                }),
                cx,
            )
        };
        match tick {
            2 => view.update(cx, |v, cx| {
                assert!(v.document_ready());
                v.open_export(cx);
                let archive = v
                    .document
                    .view
                    .as_ref()
                    .unwrap()
                    .archive_path
                    .as_ref()
                    .unwrap();
                assert_eq!(
                    Path::new(&v.document.export.output_path),
                    Path::new(archive).with_extension("wav")
                );
                v.document.export.open = false;
                self.original_zoom = v.zoom;
                // The opening eight beats should occupy a 12-point clip plus its gap.
                v.zoom = 14. / 8.;
                cx.notify();
            }),
            3..=10 => {
                use crate::playlist::edit::DragMode;
                let (x, y, expected) = [
                    (3., 8., DragMode::TrimStart),
                    (9., 8., DragMode::Resize),
                    (3., 28., DragMode::Move),
                    (9., 28., DragMode::Move),
                ][(tick - 3) / 2];
                let v = view.read(cx);
                if tick % 2 == 1 {
                    let first = &v.ordered_tracks()[0].id;
                    let row = v.document.playlist.rows.borrow()[first];
                    self.at = row.origin + point(px(x), px(y));
                    down(self.at);
                } else {
                    // AppKit dispatches the native down after the GPUI borrow is released.
                    let mode = v.document.playlist.drag.as_ref().map(|d| d.mode);
                    assert!(
                        mode == Some(expected),
                        "narrow clip hit at {x}, {y} ({:?})",
                        self.at
                    );
                    up(self.at);
                }
            }
            11 => {
                eprintln!("Compact clip trim and move targets verified");
                view.update(cx, |v, cx| {
                    v.zoom = self.original_zoom;
                    crate::playlist::zoom::apply(v, 2., None);
                    cx.notify();
                });
            }
            12 => {
                let area = view.read(cx).workspace.overview.get();
                assert!(area.size.width > px(48.), "overview must remain usable");
                self.at = area.center();
                down(self.at);
            }
            13 | 17 | 20 => up(self.at),
            14 => {
                let v = view.read(cx);
                self.cue = v.cue_frame;
                let p = v.project.as_ref().unwrap();
                assert!(
                    (p.beat(self.cue) - 52.).abs() < 1.,
                    "overview should locate the middle of the timeline"
                );
                self.start = v.workspace.arrangement.offset().x;
                assert!(self.start < px(-1.));
            }
            15 => down(self.at),
            16 => {
                self.at.x += px(30.);
                dispatch(
                    window,
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position: self.at,
                        pressed_button: Some(MouseButton::Left),
                        ..Default::default()
                    }),
                    cx,
                );
            }
            18 => {
                let v = view.read(cx);
                assert_eq!(v.cue_frame, self.cue, "dragging the overview must not seek");
                assert!(v.workspace.arrangement.offset().x < self.start);
                assert!(v.workspace.gesture.is_none());
                let first = &v.ordered_tracks()[0].id;
                self.at = v.document.playlist.controls.borrow()
                    [&format!("track-instrument-{first}")]
                    .center();
            }
            19 => down(self.at),
            22 => {
                let v = view.read(cx);
                assert_eq!(v.plugin_windows.len(), 1);
                let plugin = v.plugin_windows.values().next().unwrap();
                assert!(plugin.read(cx).panel.is_some());
                crate::capture::plugins::synth::visible_oscillators(v, plugin, cx);
                assert!(!v.document.view.as_ref().unwrap().modified);
                self.complete = true;
                eprintln!("Overview click, zoom, pan, instrument and archive export verified");
            }
            _ => {}
        }
    }
}
