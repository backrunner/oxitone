//! Small, non-interactive diagrams for the unpopulated DAW surfaces.
use super::theme::Theme;
use crate::app::preview::alpha;
use gpui::{prelude::*, *};

#[derive(Clone, Copy)]
pub(crate) enum Sketch {
    Timeline,
    Keys,
    Faders,
    Stems,
}

pub(crate) fn draw(theme: Theme, kind: Sketch) -> impl IntoElement {
    let (width, height) = match kind {
        Sketch::Timeline => (152., 66.),
        Sketch::Keys => (102., 38.),
        Sketch::Faders => (66., 50.),
        Sketch::Stems => (164., 72.),
    };
    canvas(
        |_, _, _| {},
        move |at, _, w, _| {
            let t = theme;
            let mut rect = |x, y, width, height, color, opacity, radius| {
                let bounds =
                    Bounds::new(at.origin + point(px(x), px(y)), size(px(width), px(height)));
                w.paint_quad(fill(bounds, alpha(color, opacity)).corner_radii(px(radius)));
            };
            match kind {
                Sketch::Stems => {
                    // A single signal fans out into three aligned clips.
                    for (index, color) in [t.accent, t.secondary, t.gold].into_iter().enumerate() {
                        let y = 4. + index as f32 * 24.;
                        rect(92., y, 72., 16., color, 0.11, 3.);
                        rect(76., y + 7., 12., 2., t.muted, 0.42, 1.);
                        for i in 0..16 {
                            let height = 2. + ((i * 7 + index * 4) % 11) as f32;
                            rect(
                                96. + i as f32 * 4.,
                                y + 8. - height * 0.5,
                                2.,
                                height,
                                color,
                                0.9,
                                1.,
                            );
                        }
                    }
                    rect(76., 11., 2., 50., t.muted, 0.42, 1.);
                    rect(62., 35., 14., 2., t.muted, 0.42, 1.);
                    rect(0., 12., 58., 48., t.accent, 0.1, 4.);
                    for (i, h) in [6., 12., 22., 14., 32., 20., 10., 28., 36., 18., 12., 5.]
                        .into_iter()
                        .enumerate()
                    {
                        rect(6. + i as f32 * 4., 36. - h * 0.5, 2.5, h, t.accent, 0.9, 1.);
                    }
                }
                Sketch::Timeline => {
                    for y in [6., 26., 46.] {
                        rect(0., y, 152., 16., t.muted, 0.09, 3.);
                    }
                    for i in 0..7 {
                        rect(8. + i as f32 * 22.5, 6., 1., 56., t.muted, 0.23, 0.);
                    }
                    for (x, y, length, color) in [
                        (8., 6., 64., t.accent),
                        (75.5, 6., 42., t.accent),
                        (30.5, 26., 42., t.secondary),
                        (75.5, 26., 64., t.secondary),
                        (8., 46., 20., t.gold),
                        (30.5, 46., 20., t.gold),
                        (53., 46., 20., t.gold),
                    ] {
                        rect(x, y, length, 16., color, 0.25, 3.);
                        rect(x, y, length, 3., color, 0.9, 1.);
                        for j in 0..(length / 11.) as u8 {
                            rect(
                                x + 3. + f32::from(j) * 11.,
                                y + if j % 2 == 1 { 6. } else { 10. },
                                8.,
                                2.,
                                color,
                                0.9,
                                1.,
                            );
                        }
                    }
                    rect(96., 2., 1., 64., t.text, 0.96, 0.);
                    rect(93., 1., 7., 5., t.text, 1., 1.);
                }
                Sketch::Keys => {
                    for i in 0..8 {
                        rect(
                            i as f32 * 13.,
                            0.,
                            11.,
                            37.,
                            if i == 3 { t.accent } else { t.muted },
                            if i == 3 { 0.85 } else { 0.3 },
                            2.,
                        );
                    }
                    for i in [1, 2, 4, 5, 6] {
                        rect(i as f32 * 13. - 5., 0., 8., 22., t.panel, 1., 1.);
                    }
                }
                Sketch::Faders => {
                    for (i, offset) in [18., 6., 31., 14.].into_iter().enumerate() {
                        let x = i as f32 * 18.;
                        rect(x + 5., 0., 2., 49., t.muted, 0.3, 1.);
                        rect(x + 5., offset + 4., 2., 45. - offset, t.accent, 0.56, 1.);
                        rect(x, offset, 12., 8., t.muted, 1., 1.5);
                        rect(x + 1., offset + 3., 10., 2., t.panel, 1., 1.);
                    }
                }
            }
        },
    )
    .w(px(width))
    .h(px(height))
    .flex_shrink_0()
}
