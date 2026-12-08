//! Meter/fader readouts: native canvas painting, no musical gestures or setters.
//! The fader scale (130 px for 66 dB) is shared with `mixer_edit::adjust`.
use crate::{
    app::preview::alpha,
    ui::theme::{mix, Theme},
};
use gpui::{prelude::*, *};

const TRAVEL: f32 = 130.;
fn scale(db: f32) -> f32 {
    (1. - (db + 60.) / 66.).clamp(0., 1.) * TRAVEL
}

pub fn meter(level: f32, peak: f32, rms: f32, tint: u32, theme: Theme) -> impl IntoElement {
    let mut root = div()
        .relative()
        .w_full()
        .h(px(160.))
        .flex_shrink_0()
        .rounded(px(6.))
        .bg(rgb(theme.inset))
        .border_1()
        .border_color(alpha(theme.border, 0.8));
    for v in [0., -12., -24., -48.] {
        root = root.child(
            div()
                .absolute()
                .left(px(4.))
                .top(px(14. + scale(v)))
                .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
                .text_size(px(8.))
                .text_color(rgb(theme.muted))
                .child(format!("{v:.0}")),
        );
    }
    root.child(
        div()
            .absolute()
            .top(px(2.))
            .right(px(5.))
            .text_size(px(7.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme.muted))
            .child("P  RMS"),
    )
    .child(
        canvas(
            |_, _, _| {},
            move |at, _, window, _| {
                let draw = |window: &mut Window, x, y, w, h, color, round| {
                    window.paint_quad(
                        fill(
                            Bounds::new(at.origin + point(px(x), px(y)), size(px(w), px(h))),
                            color,
                        )
                        .corner_radii(px(round)),
                    );
                };
                let cap = 12. + scale(20. * level.max(1e-6).log10());
                // Fader slot with the current level filled below the cap.
                draw(window, 32., 17., 3., 132., rgb(theme.border), 1.5);
                draw(
                    window,
                    32.,
                    cap + 6.,
                    3.,
                    (149. - cap - 6.).max(0.),
                    alpha(tint, 0.8),
                    1.5,
                );
                for v in [6., 0., -12., -24., -36., -48., -60.] {
                    draw(
                        window,
                        26.,
                        17. + scale(v),
                        4.,
                        1.,
                        alpha(theme.muted, 0.5),
                        0.,
                    );
                }
                for (x, value, color) in [(51., peak, theme.accent), (61., rms, theme.secondary)] {
                    draw(window, x - 1., 16., 8., 133., rgb(theme.meter), 2.);
                    let db = 20. * value.max(1e-6).log10();
                    for i in 0..33 {
                        let tick = -60. + i as f32 * 2.;
                        let tone = if tick >= 0. {
                            theme.danger
                        } else if tick >= -6. {
                            theme.gold
                        } else {
                            color
                        };
                        draw(
                            window,
                            x,
                            145. - i as f32 * 4.,
                            6.,
                            3.,
                            alpha(tone, if db >= tick { 1. } else { 0.1 }),
                            0.6,
                        );
                    }
                }
                // Fader cap: soft shadow, body and a tinted index line.
                let body = if theme.dark {
                    0xd3d7de
                } else {
                    mix(theme.text, 0xffffff, 0.15)
                };
                draw(window, 20., cap + 2., 27., 14., alpha(0x000000, 0.35), 4.);
                draw(window, 20., cap, 27., 13., rgb(body), 4.);
                draw(
                    window,
                    21.,
                    cap + 1.,
                    25.,
                    5.,
                    alpha(0xffffff, if theme.dark { 0.35 } else { 0.12 }),
                    3.,
                );
                draw(window, 22., cap + 5.5, 23., 2., rgb(tint), 1.);
            },
        )
        .size_full(),
    )
}

pub fn pan(value: f32, tint: u32, theme: Theme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .h(px(31.))
        .child(crate::mixer::knob::knob(
            (value + 1.) / 2.,
            true,
            rgb(tint),
            theme,
            24.,
        ))
        .child(
            div()
                .w(px(30.))
                .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
                .text_size(px(9.5))
                .text_color(rgb(theme.muted))
                .child(if value.abs() < 0.005 {
                    "C".into()
                } else {
                    format!(
                        "{} {:.0}",
                        if value < 0. { "L" } else { "R" },
                        value.abs() * 100.
                    )
                }),
        )
}
