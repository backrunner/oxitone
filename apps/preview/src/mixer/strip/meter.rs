//! Meter and fader share a calibrated scale with drag gestures and send sliders.
use super::scale;
use crate::{
    app::preview::alpha,
    ui::theme::{mix, numeric_font, Theme},
};
use gpui::{prelude::*, *};

const SLOT: f32 = 37.;
const PEAK: f32 = 60.;
const RMS: f32 = 78.;

pub fn meter(
    height: f32,
    level: f32,
    peak: f32,
    rms: f32,
    tint: u32,
    t: Theme,
) -> impl IntoElement {
    let travel = scale::travel(height);
    let y = move |db: f64| scale::TOP + travel * (1. - scale::fraction(db) as f32);
    let mut root = div()
        .relative()
        .h(px(height))
        .w_full()
        .flex_shrink_0()
        .rounded(px(4.))
        .bg(alpha(t.inset, 0.65))
        .font(numeric_font(FontWeight::MEDIUM))
        .text_size(px(9.));
    for (x, label) in [(12., "dB"), (PEAK, "PK"), (RMS, "RMS")] {
        root = root.child(
            div()
                .absolute()
                .top(px(1.))
                .left(px(x - 10.))
                .w(px(20.))
                .text_color(rgb(t.muted))
                .text_size(px(8.))
                .text_center()
                .child(label),
        );
    }
    let ticks: &[f64] = if travel < 110. {
        &[0., -6., -12., -24., -48.]
    } else if travel < 180. {
        &[6., 0., -6., -12., -24., -36., -60.]
    } else {
        &[
            6., 3., 0., -3., -6., -9., -12., -18., -24., -36., -48., -60.,
        ]
    };
    for &db in ticks {
        let text = if db == -60. {
            "−∞".into()
        } else if db > 0. {
            format!("+{db:.0}")
        } else {
            format!("{db:.0}")
        };
        root = root.child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(y(db) - 6.))
                .w(px(20.))
                .h(px(12.))
                .flex()
                .items_center()
                .justify_end()
                .text_color(rgb(if db == 0. { t.text } else { t.muted }))
                .child(text),
        );
    }
    root.child(
        canvas(
            |_, _, _| {},
            move |at, _, w, _| {
                let rect = |x: f32, top: f32, wide: f32, high: f32| {
                    Bounds::new(at.origin + point(px(x), px(top)), size(px(wide), px(high)))
                };
                let bottom = scale::TOP + travel;
                let cap = bottom - travel * scale::position(f64::from(level)) as f32;
                w.paint_quad(
                    fill(
                        rect(SLOT - 3.5, scale::TOP - 4., 7., travel + 8.),
                        rgb(t.meter),
                    )
                    .corner_radii(px(3.)),
                );
                w.paint_quad(
                    fill(
                        rect(SLOT - 1.5, scale::TOP - 2., 3., travel + 4.),
                        rgb(t.border_strong),
                    )
                    .corner_radii(px(1.5)),
                );
                w.paint_quad(
                    fill(
                        rect(SLOT - 1.5, cap, 3., bottom - cap + 2.),
                        alpha(tint, 0.85),
                    )
                    .corner_radii(px(1.5)),
                );
                for i in 0..=22 {
                    let db = 6. - i as f64 * 3.;
                    let major = ticks.contains(&db);
                    if !major && (travel < 140. || db < -24.) {
                        continue;
                    }
                    let length = if major { 8. } else { 4. };
                    w.paint_quad(fill(
                        rect(SLOT - 5. - length, y(db) - 0.5, length, 1.),
                        if db == 0. {
                            rgb(tint)
                        } else {
                            alpha(t.muted, if major { 0.65 } else { 0.33 })
                        },
                    ));
                }
                for (x, signal, color) in [(PEAK, peak, t.accent), (RMS, rms, t.secondary)] {
                    w.paint_quad(
                        fill(
                            rect(x - 5., scale::TOP - 1., 10., travel + 2.),
                            rgb(t.meter),
                        )
                        .corner_radii(px(1.5)),
                    );
                    let signal_y = bottom - travel * scale::position(f64::from(signal)) as f32;
                    for (lo, hi, color) in [
                        (y(-6.), bottom, color),
                        (y(0.), y(-6.), t.gold),
                        (scale::TOP, y(0.), t.danger),
                    ] {
                        w.paint_quad(fill(rect(x - 4., lo, 8., hi - lo), alpha(color, 0.13)));
                        let lit = lo.max(signal_y);
                        if hi > lit {
                            w.paint_quad(fill(rect(x - 4., lit, 8., hi - lit), rgb(color)));
                        }
                    }
                }
                // The notch aligns to the same point as the scale and the live meters.
                let ink = if t.dark { 0x12161c } else { 0xcad1db };
                let (hi, lo) = if t.dark {
                    (0xe4e9ed, 0x9fa8b3)
                } else {
                    (0x4f5966, 0x20242d)
                };
                w.paint_quad(
                    fill(rect(SLOT - 12.5, cap - 7., 25., 17.), alpha(0x000000, 0.36))
                        .corner_radii(px(3.)),
                );
                w.paint_quad(
                    fill(
                        rect(SLOT - 12., cap - 7.5, 24., 15.),
                        linear_gradient(
                            180.,
                            linear_color_stop(rgb(hi), 0.),
                            linear_color_stop(rgb(lo), 1.),
                        ),
                    )
                    .corner_radii(px(2.5)),
                );
                for dy in [-4.5, 3.5] {
                    w.paint_quad(fill(rect(SLOT - 8., cap + dy, 16., 1.), alpha(ink, 0.29)));
                }
                w.paint_quad(fill(rect(SLOT - 12., cap - 1.5, 24., 3.), rgb(ink)));
                w.paint_quad(fill(
                    rect(SLOT - 11., cap - 0.75, 22., 1.5),
                    rgb(mix(tint, 0xffffff, 0.15)),
                ));
            },
        )
        .size_full(),
    )
}

pub fn pan(value: f32, tint: u32, theme: Theme) -> Div {
    let active = value.abs() >= 0.005;
    let side = |left: bool| {
        let on = active && left == (value < 0.);
        let label = if left { "L" } else { "R" };
        div()
            .flex_1()
            .min_w_0()
            .text_center()
            .font(numeric_font(if on {
                FontWeight::BOLD
            } else {
                FontWeight::MEDIUM
            }))
            .text_size(px(10.))
            .text_color(rgb(if on {
                mix(tint, theme.text, 0.36)
            } else {
                theme.muted
            }))
            .child(if on {
                format!("{label}{:.0}", value.abs() * 100.)
            } else {
                label.into()
            })
    };
    div()
        .flex()
        .items_center()
        .h(px(32.))
        .px(px(3.))
        .child(side(true))
        .child(crate::mixer::knob::knob(
            (value + 1.) / 2.,
            true,
            rgb(tint),
            theme,
            31.,
        ))
        .child(side(false))
}
