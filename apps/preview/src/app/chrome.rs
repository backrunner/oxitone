use crate::ui::tokens::font;
use crate::{app::preview::*, ui::icons::Icon, ui::theme::numeric_font};
use gpui::{prelude::*, *};

impl Preview {
    pub(crate) fn title_transport(&self, wide: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let frame = self.position_frame();
        let beat = self.project.as_ref().map_or(0., |p| p.beat(frame));
        let (bar, within) = self
            .project
            .as_ref()
            .map(|p| {
                p.plan
                    .time_signatures
                    .beat_to_bar_beat(oxitone_core::Beat::from_f64(beat).unwrap())
            })
            .unwrap_or((1, oxitone_core::Beat::ZERO));
        let seconds = self.project.as_ref().map_or(0., |p| {
            frame as f64 / f64::from(p.snapshot.sample_rate.max(1))
        });
        let playing = self.is_playing();
        let bounds = self.transport_bounds.clone();
        let mut display = t
            .display()
            .h(px(32.))
            .px_3()
            .gap_3()
            // A lit counter while the transport runs.
            .when(playing, |d| {
                d.border_color(alpha(t.accent, 0.45))
                    .shadow(vec![BoxShadow {
                        color: alpha(t.accent, 0.22).into(),
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(10.),
                        spread_radius: px(0.),
                        inset: false,
                    }])
            })
            .child(
                div()
                    .min_w(px(84.))
                    .font(numeric_font(FontWeight::SEMIBOLD))
                    .text_size(px(font::DISPLAY))
                    .text_color(rgb(if playing { t.accent } else { t.text }))
                    .child(format!(
                        "{:03}.{:02}.{:03}",
                        bar,
                        within.to_f64().floor() as u32 + 1,
                        (within.to_f64().fract() * 960.) as u32
                    )),
            );
        if wide {
            display = display.child(t.separator()).child(
                div()
                    .min_w(px(58.))
                    .font(numeric_font(FontWeight::MEDIUM))
                    .text_size(px(font::SMALL))
                    .text_color(rgb(t.muted))
                    .child(format!(
                        "{}:{:02}.{:03}",
                        (seconds / 60.).floor() as u64,
                        (seconds % 60.).floor() as u64,
                        ((seconds.fract()) * 1000.).floor() as u64
                    )),
            );
        }
        div()
            .id("transport-controls")
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .child(
                canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(
                t.tool_group()
                    .h(px(32.))
                    .child(
                        t.lamp_button(
                            "play",
                            if playing { Icon::Pause } else { Icon::Play },
                            "Play / pause · Space",
                            playing,
                        )
                        .opacity(if self.project.is_some() { 1. } else { 0.4 })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.workspace_focus.focus(window, cx);
                            this.toggle_playback();
                            cx.notify();
                        })),
                    )
                    .child(
                        t.icon_button("stop", Icon::Stop, "Stop · Shift Space")
                            .h(px(26.))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.workspace_focus.focus(window, cx);
                                this.stop_at_cue();
                                cx.notify();
                            })),
                    )
                    .child(
                        t.icon_tool("loop", Icon::Loop, "Loop · L", self.loop_enabled)
                            .h(px(26.))
                            .opacity(if self.project.is_some() { 1. } else { 0.4 })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.workspace_focus.focus(window, cx);
                                if this.project.is_some() {
                                    this.toggle_loop();
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(display)
    }

    pub(crate) fn playlist_zoom(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .flex_shrink_0()
            .child(
                t.icon_button("playlist-fit", Icon::Fit, "Fit arrangement")
                    .size(px(24.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.workspace.playlist_fitted = false;
                        this.workspace.arrangement.set_offset(point(px(0.), px(0.)));
                        cx.notify();
                    })),
            )
            .child(
                t.icon_button("zoom-out", Icon::Minus, "Zoom out")
                    .size(px(24.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        crate::playlist::zoom::apply(this, 1. / 1.25, None);
                        cx.notify();
                    })),
            )
            .child(
                t.icon_button("zoom-in", Icon::Plus, "Zoom in")
                    .size(px(24.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        crate::playlist::zoom::apply(this, 1.25, None);
                        cx.notify();
                    })),
            )
    }
}
