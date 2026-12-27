//! One content renderer for stationary, dragged and pending Playlist items.
use crate::{
    app::preview::{alpha, Preview},
    playlist::edit::{DragMode, ResourceKind},
    ui::tokens::radius,
};
use gpui::{prelude::*, *};

/// `clips` are the lane's visible items in paint order.
pub fn view(
    this: &Preview,
    mut lane: Div,
    tint: u32,
    clips: Vec<crate::playlist::actions::Clip>,
    cx: &mut Context<Preview>,
) -> Div {
    let project = this.project.as_ref().unwrap();
    let theme = this.theme;
    let drag = this.document.playlist.drag.as_ref().or_else(|| {
        this.document
            .playlist
            .pending
            .as_ref()
            .filter(|_| this.presentation_active())
    });
    for clip in clips {
        let selected = this.document.playlist.selection.contains(&clip.id)
            || this
                .document
                .playlist
                .selected
                .as_ref()
                .is_some_and(|s| s.1 == clip.id)
            || (!this.document.playlist.focused && this.selected_clip.as_ref() == Some(&clip.id))
            || drag.is_some_and(|d| {
                d.moved
                    && d.resource == clip.resource
                    && d.target
                        .as_ref()
                        .is_some_and(|(t, b)| t == &clip.track && *b == clip.start)
            });
        let color = if clip.kind == ResourceKind::Automation {
            theme.gold
        } else {
            tint
        };
        let content = if clip.enabled {
            theme.clip_content(color)
        } else {
            theme.muted
        };
        let height = crate::playlist::lane::ROW - 6.;
        let left = clip.start as f32 * this.zoom;
        let width = (clip.length as f32 * this.zoom - 2.).max(2.);
        let layout = super::clip_header::ClipLayout::new(width, height);
        let mut item = div()
            .id(SharedString::from(clip.id.clone()))
            .absolute()
            .left(px(left))
            .top(px(3.))
            .w(px(width))
            .h(px(height))
            .rounded(px(radius::SM))
            .overflow_hidden()
            .border_1()
            .border_color(if selected {
                rgb(theme.text)
            } else {
                alpha(color, if clip.enabled { 0.42 } else { 0.18 })
            })
            // Selection adds an outer ring so it reads at any zoom and on any track hue.
            .when(selected, |d| {
                d.shadow(vec![BoxShadow {
                    inset: false,
                    color: alpha(color, 0.60).into(),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(8.),
                    spread_radius: px(1.),
                }])
            })
            .bg(linear_gradient(
                180.,
                linear_color_stop(rgb(theme.clip_body(color, true, clip.enabled)), 0.),
                linear_color_stop(rgb(theme.clip_body(color, false, clip.enabled)), 1.),
            ))
            .hover(move |style| style.border_color(rgb(color)))
            .cursor_pointer();
        let (caption, tip) = layout.caption(this, &clip, color, selected);
        item = item.child(caption).when_some(tip, |item, text| {
            item.tooltip(move |_, cx| crate::ui::controls::tip(theme, text.clone(), cx))
        });
        let body = div()
            .relative()
            .h(px(height - layout.header - 2.))
            .px(px(layout.inset))
            .py(px(2.))
            // Disabled clips sit under the "no content" hatch; their notes stay on top.
            .when(!clip.enabled, |d| {
                d.child(div().absolute().size_full().bg(theme.hatch()))
            });
        match clip.kind {
            ResourceKind::Pattern => {
                item = item.child(body.child(crate::pattern::thumbnail::view(
                    project.clone(),
                    clip.clone(),
                    content,
                )))
            }
            ResourceKind::Automation => {
                item = item.child(body.child(crate::automation::thumbnail::view(
                    project.clone(),
                    &clip.resource,
                    clip.source_offset,
                    clip.length,
                    content,
                )))
            }
            ResourceKind::Sample => {
                item = item.child(body.child(crate::playlist::sample_waveform::view(
                    project.clone(),
                    clip.clone(),
                    content,
                )))
            }
        }
        // One layer per clip keeps its quads, title and nested thumbnail in their usual
        // order, and later (overlapping) clips still draw above it; the outset covers the
        // selection ring.
        let item = item
            .child(super::actions::edge(
                this,
                clip.clone(),
                true,
                layout.handle,
                cx,
            ))
            .child(super::actions::edge(
                this,
                clip.clone(),
                false,
                layout.handle,
                cx,
            ))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event, window, cx| {
                    this.workspace_focus.focus(window, cx);
                    this.start_playlist_tool(event);
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.begin_clip(
                        &clip,
                        if event.modifiers.shift {
                            DragMode::Copy
                        } else {
                            DragMode::Move
                        },
                        event,
                        window,
                        cx,
                    );
                    if clip.kind == ResourceKind::Automation {
                        this.document.automation.selected = Some(clip.resource.clone());
                        if event.click_count == 2 {
                            this.document.playlist.drag = None;
                            this.document.automation.open = true;
                            this.document
                                .windows
                                .focus(crate::workspace::windows::manager::WindowId::Automation);
                        }
                    }
                    cx.stop_propagation();
                    cx.notify();
                }),
            );
        lane = lane.child(crate::ui::paint_layer::layer(item));
    }
    lane
}
