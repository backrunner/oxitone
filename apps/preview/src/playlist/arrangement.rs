//! Playlist with pinned track headers/ruler and note thumbnails inside clips.
use crate::{app::preview::Preview, workspace::state::Axis};
use gpui::{prelude::*, *};

pub const SIDEBAR: f32 = 200.;
pub fn view(
    this: &mut Preview,
    window_width: f32,
    height_limit: f32,
    cx: &mut Context<Preview>,
) -> impl IntoElement {
    let theme = this.theme;
    let drop_viewport = this.document.playlist.viewport.clone();
    let project = this.project.as_ref().unwrap();
    let viewport = (window_width - SIDEBAR - 10.).max(1.);
    if !this.workspace.playlist_fitted {
        this.zoom = (viewport / project.end() as f32).clamp(0.01, 120.);
        this.workspace.playlist_fitted = true;
    }
    let zoom = this.zoom;
    let timeline_end = (project.end() + 8.).max(16.);
    let width = (timeline_end as f32 * zoom).max(viewport);
    let cursor = project.beat(this.position_frame()) as f32 * zoom;
    let offset = this.workspace.arrangement.offset();
    let left = -f32::from(offset.x);
    let grid = std::rc::Rc::new(crate::transport::timeline_grid::timeline(
        &project.plan.time_signatures,
        zoom,
        left - zoom * 4.,
        left + viewport + zoom * 8.,
        timeline_end,
    ));
    // Subtract the fixed-height header and ruler from this frame's upper bound.
    let visible = crate::playlist::visible::Visible::new(
        offset,
        viewport.max(f32::from(drop_viewport.get().size.width)),
        height_limit - crate::ui::tokens::size::PANEL_HEADER - super::ruler::HEIGHT,
    );
    let ruler = super::ruler::view(this, grid.clone(), width, cursor, visible, cx);
    let (lanes, headers) = crate::playlist::lane::rows(this, width, cursor, grid, visible, cx);
    div()
        .flex_1()
        .min_h(px(120.))
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            theme
                .panel_bar()
                .gap(px(if window_width < 870. { 6. } else { 12. }))
                .when(window_width >= 850., |bar| {
                    bar.child(
                        theme
                            .panel_title(crate::ui::icons::Icon::Arrange, "Arrangement")
                            .w(px(if window_width >= 960. {
                                SIDEBAR - 24.
                            } else {
                                116.
                            })),
                    )
                })
                .child(
                    crate::playlist::tools::view(this, window_width, cx)
                        .id("arrangement-tools")
                        .min_w_0()
                        .overflow_x_scroll(),
                )
                .when(window_width >= 670., |bar| {
                    bar.child(crate::playlist::overview::view(
                        this, width, viewport, cursor, cx,
                    ))
                })
                .when(window_width < 670., |bar| bar.child(div().flex_1()))
                .child(crate::workspace::dock::dock_tabs(this, cx))
                .child(this.playlist_zoom(cx)),
        )
        .child(
            div()
                .h(px(crate::playlist::ruler::HEIGHT))
                .flex_shrink_0()
                .flex()
                .bg(rgb(theme.panel))
                .child(
                    div()
                        .w(px(SIDEBAR))
                        .h_full()
                        .flex_shrink_0()
                        .px_3()
                        .flex()
                        .items_center()
                        .border_r_1()
                        .border_b_1()
                        .border_color(rgb(theme.border))
                        .child(super::channel_tools::shortcuts(this, cx)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .relative()
                        .overflow_hidden()
                        .id("playlist-ruler")
                        .cursor_crosshair()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, event, window, cx| {
                                this.workspace_focus.focus(window, cx);
                                this.press_playlist(event);
                                cx.notify();
                            }),
                        )
                        .child(div().absolute().left(offset.x).child(ruler)),
                ),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .child(
                    div()
                        .relative()
                        .w(px(SIDEBAR))
                        .flex_shrink_0()
                        .overflow_hidden()
                        .bg(rgb(theme.panel))
                        .child(headers),
                )
                .child(
                    div()
                        .id("arrangement-scroll")
                        .relative()
                        .child(
                            canvas(
                                move |bounds, _, _| drop_viewport.set(bounds),
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .size_full(),
                        )
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_scroll()
                        .track_scroll(&this.workspace.arrangement)
                        // A descendant handles the wheel before GPUI's scroll container
                        // bubbles it, so Shift/zoom never also perform a native scroll.
                        .child(
                            lanes
                                .id("playlist-lanes")
                                .min_h_full()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, event, window, cx| {
                                        this.workspace_focus.focus(window, cx);
                                        this.start_playlist_tool(event);
                                        cx.notify();
                                    }),
                                )
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(|this, event, window, cx| {
                                        this.workspace_focus.focus(window, cx);
                                        this.start_playlist_tool(event);
                                        cx.notify();
                                    }),
                                )
                                .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                                    let scroll = &this.workspace.arrangement;
                                    let delta = event.delta.pixel_delta(px(24.));
                                    if event.modifiers.platform || event.modifiers.control {
                                        let scale = (f32::from(delta.y) / 150.).exp();
                                        super::zoom::apply(this, scale, Some(event.position.x));
                                    } else {
                                        let delta = if event.modifiers.shift {
                                            point(delta.x + delta.y, px(0.))
                                        } else {
                                            delta
                                        };
                                        let max = scroll.max_offset();
                                        scroll.set_offset(point(
                                            (scroll.offset().x + delta.x).clamp(-max.x, px(0.)),
                                            (scroll.offset().y + delta.y).clamp(-max.y, px(0.)),
                                        ));
                                    }
                                    cx.stop_propagation();
                                    cx.notify();
                                })),
                        ),
                )
                .child(crate::ui::scrollbar::view(
                    "playlist-vertical",
                    Axis::Vertical,
                    &this.workspace.arrangement,
                    this,
                    cx,
                ))
                .children(super::empty::view(this, viewport, cx)),
        )
        .child(
            div()
                .pl(px(SIDEBAR))
                .pr(px(10.))
                .child(crate::ui::scrollbar::view(
                    "playlist-horizontal",
                    Axis::Horizontal,
                    &this.workspace.arrangement,
                    this,
                    cx,
                )),
        )
}
