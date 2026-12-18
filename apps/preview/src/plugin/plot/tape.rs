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
use std::f32::consts::TAU;

pub(super) fn view(
    this: &PluginWindow,
    layout: super::navigation::Layout,
    editable: bool,
    cx: &mut Context<PluginWindow>,
) -> Div {
    let t = this.panel_theme();
    let compact = layout.columns != 3;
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
    let phase = this.reels.angle();
    let (wow, flutter) = (get("wow"), get("flutter"));
    let footprint = if compact { 62. } else { 76. };
    let mut rolls = div().flex().flex_grow(1.).flex_shrink_0().relative().child(
        div()
            .absolute()
            .top_0()
            .bottom(px(footprint))
            .w_full()
            .child(
                canvas(
                    |_, _, _| {},
                    move |at, _, w, _| super::deck::paint(at, wow, flutter, phase, t, w),
                )
                .size_full(),
            ),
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
            .gap_1()
            .child(div().flex_grow(1.).h(px(if compact { 102. } else { 155. })))
            .child(
                div()
                    .text_color(rgb(color))
                    .text_size(px(font::SMALL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{label}  {:.0}%", amount * 100.)),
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
                .h(px(if compact { 25. } else { 39. })),
            )
            .child(
                div()
                    .text_color(rgb(t.muted))
                    .text_size(px(font::CAPTION))
                    .child(format!("{rate:.2} Hz  ·  {:.0} µs", scale * amount)),
            );
        rolls = rolls.child(horizontal_surface(roll, id, this, cx));
    }
    div()
        .when(compact, |d| d.w_full())
        .when(!compact, |d| {
            d.flex_1().min_w_0().flex_basis(relative(1. / 3.))
        })
        .bg(rgb(t.scope))
        .pb_2()
        .flex()
        .flex_col()
        .min_w_0()
        .child(
            layout.heading(
                "Tape motion".into(),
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
