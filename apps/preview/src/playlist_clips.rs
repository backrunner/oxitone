//! One content renderer for stationary, dragged and pending Playlist items.
use crate::{
    playlist_edit::{DragMode, ResourceKind},
    ui::{alpha, Preview},
    ui_tokens::{font, radius},
};
use gpui::{prelude::*, *};
use oxitone_core::wire::TrackSpec;

pub fn view(
    this: &Preview,
    mut lane: Div,
    track: &TrackSpec,
    tint: u32,
    clips: &[crate::playlist_actions::Clip],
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
    for clip in clips.iter().filter(|c| c.track == track.id).cloned() {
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
        let header = if clip.enabled {
            theme.clip_header(color)
        } else {
            crate::theme::mix(theme.clip_header(color), theme.lanes[0], 0.6)
        };
        let content = theme.clip_content(color);
        let height = crate::playlist_lane::ROW - 8.;
        let mut item = div()
            .id(SharedString::from(clip.id.clone()))
            .absolute()
            .left(px(clip.start as f32 * this.zoom))
            .top(px(3.))
            .w(px((clip.length as f32 * this.zoom - 1.).max(2.)))
            .h(px(height))
            .rounded(px(radius::SM))
            .overflow_hidden()
            .border_1()
            .border_color(if selected {
                rgb(theme.text)
            } else {
                alpha(color, if clip.enabled { 0.85 } else { 0.35 })
            })
            // Selection adds an outer ring so it reads at any zoom and on any track hue.
            .when(selected, |d| {
                d.shadow(vec![BoxShadow {
                    color: alpha(theme.text, 0.35).into(),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.),
                }])
            })
            .bg(alpha(
                color,
                theme.clip_opacity * if clip.enabled { 1. } else { 0.4 },
            ))
            .hover(move |style| style.border_color(rgb(theme.text)))
            .cursor_pointer();
        let title = match clip.kind {
            ResourceKind::Pattern => project.pattern_label(&clip.resource),
            ResourceKind::Sample => project
                .snapshot
                .samples
                .iter()
                .find(|s| s.id == clip.resource)
                .and_then(|s| std::path::Path::new(&s.asset_uri).file_name())
                .map_or_else(|| "Audio clip".into(), |n| n.to_string_lossy().into_owned()),
            ResourceKind::Automation => project
                .snapshot
                .automation
                .iter()
                .find(|s| s.id == clip.resource)
                .map_or_else(|| "Automation".into(), |s| project.automation_label(s)),
        };
        let badge = (clip.kind == ResourceKind::Sample).then(|| {
            let source_id = clip.id.strip_prefix("playlist-copy-").unwrap_or(&clip.id);
            let sync = project
                .snapshot
                .sample_clips
                .iter()
                .find(|s| s.id == source_id)
                .and_then(|s| s.tempo_sync);
            match sync {
                Some(oxitone_core::wire::TempoSync::Stretch) => "STRETCH",
                Some(oxitone_core::wire::TempoSync::Repitch) => "REPITCH",
                _ => "AUDIO",
            }
        });
        let ink = if clip.enabled {
            theme.on_color(header)
        } else {
            theme.muted
        };
        item = item.child(
            div()
                .h(px(15.))
                .flex_shrink_0()
                .px(px(5.))
                .flex()
                .items_center()
                .gap_1()
                .overflow_hidden()
                .bg(rgb(header))
                .text_size(px(font::CAPTION))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(ink))
                .child(div().flex_1().min_w_0().truncate().child(title))
                .when_some(badge, |d, badge| {
                    d.child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(font::NANO))
                            .font_weight(FontWeight::BOLD)
                            .opacity(0.75)
                            .child(badge),
                    )
                }),
        );
        let body = div()
            .relative()
            .h(px(height - 17.))
            .px(px(3.))
            .py(px(2.))
            // Disabled clips sit under the "no content" hatch; their notes stay on top.
            .when(!clip.enabled, |d| {
                d.child(div().absolute().size_full().bg(theme.hatch()))
            });
        match clip.kind {
            ResourceKind::Pattern => {
                item = item.child(body.child(crate::pattern_preview::thumbnail(
                    project.clone(),
                    clip.clone(),
                    content,
                )))
            }
            ResourceKind::Automation => {
                item = item.child(body.child(crate::automation_thumbnail::view(
                    project,
                    &clip.resource,
                    clip.length,
                    content,
                )))
            }
            ResourceKind::Sample => {}
        }
        lane = lane.child(
            item.child(crate::playlist_actions::edge(this, clip.clone(), cx))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event, window, cx| {
                        this.workspace_focus.focus(window);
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
                        );
                        if clip.kind == ResourceKind::Automation {
                            this.document.automation.selected = Some(clip.resource.clone());
                            if event.click_count == 2 {
                                this.document.playlist.drag = None;
                                this.document.automation.open = true;
                                this.document
                                    .windows
                                    .focus(crate::window_manager::WindowId::Automation);
                            }
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }),
                ),
        );
    }
    lane
}
