//! Meter/fader readouts: native canvas painting, no musical gestures or setters.
//! Measured fader travel is shared with the gesture, including in a compact dock.
use crate::{
    app::preview::alpha,
    ui::theme::{mix, Theme},
};
use gpui::{prelude::*, *};

pub fn travel(height: f32) -> f32 {
    (height - 30.).max(1.)
}

pub fn meter(
    height: f32,
    level: f32,
    peak: f32,
    rms: f32,
    tint: u32,
    theme: Theme,
) -> impl IntoElement {
    let range = travel(height);
    let scale = move |db: f32| (1. - (db + 60.) / 66.).clamp(0., 1.) * range;
    const COLUMNS: [(f32, &str); 2] = [(52., "PK"), (70., "RMS")];
    let mut root = div()
        .relative()
        .w_full()
        .h(px(height))
        .flex_shrink_0()
        .rounded(px(2.))
        .bg(alpha(theme.inset, 0.52));
    let labels: &[f32] = if range < 76. {
        &[0., -24., -48.]
    } else {
        &[0., -12., -24., -48.]
    };
    for &v in labels {
        root = root.child(
            div()
                .absolute()
                .left(px(4.))
                .top(px(12. + scale(v)))
                .font(crate::ui::theme::numeric_font(FontWeight::MEDIUM))
                .text_size(px(8.))
                .text_color(rgb(if v == 0. { theme.text } else { theme.muted }))
                .child(format!("{v:.0}")),
        );
    }
    for (center, label) in COLUMNS {
        root = root.child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(center - 10.))
                .w(px(20.))
                .text_center()
                .text_size(px(crate::ui::tokens::font::NANO))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme.muted))
                .child(label),
        );
    }
    root.child(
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
                draw(window, 31., 16., 5., range + 4., rgb(theme.meter), 2.5);
                draw(window, 32., 17., 3., range + 2., rgb(theme.border), 1.5);
                draw(
                    window,
                    32.,
                    cap + 6.,
                    3.,
                    (range + 19. - cap - 6.).max(0.),
                    alpha(tint, 0.8),
                    1.5,
                );
                for i in 0..=11 {
                    let v = 6. - 6. * i as f32;
                    let major = i % 2 != 0;
                    draw(
                        window,
                        if major { 23. } else { 26. },
                        17. + scale(v),
                        if major { 6. } else { 3. },
                        1.,
                        if v == 0. {
                            rgb(tint)
                        } else {
                            alpha(theme.muted, if major { 0.58 } else { 0.3 })
                        },
                        0.,
                    );
                }
                for ((center, _), (value, color)) in COLUMNS
                    .into_iter()
                    .zip([(peak, theme.accent), (rms, theme.secondary)])
                {
                    let x = center - 4.;
                    draw(window, x - 1., 16., 10., range + 3., rgb(theme.meter), 1.);
                    let db = 20. * value.max(1e-6).log10();
                    let count = if range < 90. { 22 } else { 33 };
                    let height = range / count as f32;
                    for i in 0..count {
                        let tick = -60. + i as f32 * (66. / count as f32);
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
                            17. + range - (i + 1) as f32 * height,
                            8.,
                            (height - 0.8).max(1.),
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
                draw(window, 20., cap + 2., 27., 13., alpha(0x000000, 0.33), 2.);
                draw(window, 20., cap, 27., 13., rgb(body), 2.);
                draw(
                    window,
                    21.,
                    cap + 1.,
                    25.,
                    5.,
                    alpha(0xffffff, if theme.dark { 0.28 } else { 0.10 }),
                    1.,
                );
                draw(window, 21., cap + 5., 25., 3., alpha(0x091422, 0.58), 1.);
                draw(window, 22., cap + 5.5, 23., 2., rgb(tint), 1.);
                for dy in [2.5, 10.] {
                    draw(
                        window,
                        27.,
                        cap + dy,
                        13.,
                        0.65,
                        alpha(theme.inset, 0.45),
                        0.,
                    );
                }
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
        .h(px(26.))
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
                .text_size(px(crate::ui::tokens::font::CAPTION))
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
