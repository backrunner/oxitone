//! Harmonics of one displayed source cycle. A rectangular window is intentional:
//! the 257th sample closes the cycle and is not duplicated in the transform.
use crate::{
    app::preview::alpha,
    ui::{theme::Theme, tokens::font},
};
use gpui::{prelude::*, *};
const COUNT: usize = 32;
const N: usize = 256;

fn amplitudes(cycle: &[f32]) -> [f32; COUNT] {
    debug_assert_eq!(cycle.len(), N + 1);
    std::array::from_fn(|i| {
        let phase = std::f64::consts::TAU * (i + 1) as f64 / N as f64;
        let (sin, cos) = phase.sin_cos();
        let mut unit = (1., 0.);
        let mut sum = (0., 0.);
        for &sample in cycle.iter().take(N) {
            sum.0 += unit.0 * f64::from(sample);
            sum.1 += unit.1 * f64::from(sample);
            unit = (unit.0 * cos - unit.1 * sin, unit.0 * sin + unit.1 * cos);
        }
        (sum.0.hypot(sum.1) * 2. / N as f64) as f32
    })
}

pub(super) fn view(cycle: &[f32], theme: Theme) -> Div {
    let bins = amplitudes(cycle);
    div()
        .h(px(24.))
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_size(px(font::CAPTION))
                .text_color(rgb(theme.muted))
                .child("Harmonics"),
        )
        .child(
            canvas(
                |_, _, _| {},
                move |at, _, w, _| {
                    let step = at.size.width / COUNT as f32;
                    for (i, amplitude) in bins.iter().enumerate() {
                        let x = at.left() + step * i as f32;
                        let y = (1. + amplitude.max(1e-6).log10() / 3.).clamp(0., 1.);
                        let h = at.size.height * y;
                        let width = (step * 0.64).max(px(1.));
                        w.paint_quad(fill(
                            Bounds::new(point(x, at.bottom() - px(1.)), size(width, px(1.))),
                            alpha(theme.muted, 0.38),
                        ));
                        if h > px(0.45) {
                            w.paint_quad(fill(
                                Bounds::new(point(x, at.bottom() - h), size(width, h)),
                                alpha(theme.accent, 0.82),
                            ));
                        }
                    }
                },
            )
            .flex_1()
            .h(px(15.)),
        )
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/partials.rs"]
mod tests;
