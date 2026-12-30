//! Tape motion controls. The fixed dial scale reads modulation independent of hub rotation.
//! The two lower traces show a fixed 2.7 seconds of the nominal delay modulation.
use crate::{
    app::preview::alpha,
    plugin::{
        controls::input::horizontal_surface, panel::window::PluginWindow, plot::visuals::trace,
    },
    ui::tokens::font,
};
use gpui::{prelude::*, *};
use std::{f32::consts::TAU, time::Instant};

/// Own frame requests on the moving surface. The rest of the instrument
/// follows document, level and transport notifications as before.
pub(super) struct Surface(WeakEntity<PluginWindow>);

impl Render for Surface {
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let panel = self.0.clone();
        canvas(
            |_, _, _| {},
            move |at, _, w, cx| {
                let Some(window) = panel.upgrade() else {
                    return;
                };
                let plugin = window.read(cx);
                let (phase, moving) = plugin.reels.pose(Instant::now());
                let t = plugin.screen_theme();
                let amount = |id: &str| {
                    plugin
                        .details
                        .as_ref()
                        .and_then(|d| d.parameters.iter().find(|p| !p.host && p.spec.id == id))
                        .map_or(0., |p| p.value as f32)
                };
                let (wow, flutter) = (amount("wow"), amount("flutter"));
                crate::capture::panel_frames::animated(phase);
                crate::capture::tape_frames::paint(phase, w.is_window_active(), || {
                    super::deck::paint(at, wow, flutter, phase, t, w, cx)
                });
                if moving
                    && !crate::ui::motion::reduced(cx)
                    && w.content_mask().bounds.intersects(&at)
                {
                    w.request_animation_frame();
                }
            },
        )
        .size_full()
    }
}

pub(super) fn view(
    this: &PluginWindow,
    layout: super::navigation::Layout,
    editable: bool,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.screen_theme();
    let compact = layout.narrow;
    let Some(details) = this.details.as_ref() else {
        return div();
    };
    let get = |id: &str| {
        details
            .parameters
            .iter()
            .find(|p| !p.host && p.spec.id == id)
            .map_or(0., |p| p.value as f32)
    };
    let panel = cx.weak_entity();
    let surface = this
        .reels
        .surface
        .get_or_init(|| cx.new(|_| Surface(panel)))
        .clone();
    let footprint = if compact { 42. } else { 57. };
    let mut rolls = div().flex().flex_grow(1.).flex_shrink_0().relative().child(
        div()
            .absolute()
            .top_0()
            .bottom(px(footprint))
            .w_full()
            .child(surface),
    );
    for (id, label, rate, scale, color) in [
        ("wow", "Wow", 0.37, 1000., t.accent),
        ("flutter", "Flutter", 6.71, 120., t.secondary),
    ] {
        let amount = get(id);
        let roll = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .child(div().flex_grow(1.).h(px(if compact { 124. } else { 201. })))
            .child(
                div()
                    .w_full()
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(if compact { font::CAPTION } else { font::SMALL }))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(color))
                            .child(format!("{label}  {:.0}%", amount * 100.)),
                    )
                    .child(div().text_color(rgb(t.muted)).child(if compact {
                        format!("{rate:.2} Hz")
                    } else {
                        format!("{rate:.2} Hz   {:.0} µs", scale * amount)
                    })),
            )
            .child(
                canvas(
                    |_, _, _| {},
                    move |at, _, win, _| {
                        trace(
                            at,
                            [(0.09, 0.5), (0.91, 0.5)].into_iter(),
                            alpha(t.border_strong, 0.75).into(),
                            1.,
                            win,
                        );
                        trace(
                            at,
                            (0..=224).map(|i| {
                                let x = i as f32 / 224.;
                                let phase = TAU * rate * 2.7 * x;
                                let wave = phase.sin()
                                    + if rate < 1. {
                                        0.2 * (phase * 3.).sin()
                                    } else {
                                        0.
                                    };
                                (0.09 + 0.82 * x, 0.5 - wave * amount * 0.42)
                            }),
                            rgb(color).into(),
                            1.6,
                            win,
                        );
                    },
                )
                .w_full()
                .h(px(if compact { 23. } else { 37. })),
            );
        rolls = rolls.child(horizontal_surface(roll, id, this, cx));
    }
    div()
        .w_full()
        .flex_grow(1.)
        .pb_2()
        .flex()
        .flex_col()
        .min_w_0()
        .child(
            layout.heading(
                Some("Tape transport".into()),
                div()
                    .text_right()
                    .text_size(px(font::CAPTION))
                    .text_color(rgb(t.accent))
                    .child(if get("speed") < 0.5 {
                        "15 IPS"
                    } else {
                        "30 IPS"
                    }),
                this,
                cx,
            ),
        )
        .child(rolls.id("deck-reels").tooltip(move |_, cx| {
            crate::ui::controls::tip(
                t,
                if editable {
                    "Drag a reel · Shift for precision · Double-click to reset"
                } else {
                    "Source modulation · 2.7 s"
                },
                cx,
            )
        }))
}
