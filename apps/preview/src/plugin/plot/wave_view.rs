use super::wave_source::WaveSource;
use crate::{
    app::preview::alpha,
    plugin::plot::visuals::{caption, grid},
    ui::theme::Theme,
};
use gpui::{prelude::*, *};
use oxitone_instruments::wavetable::preview_sub_cycle;

pub fn oscillator(source: WaveSource<'_>, theme: Theme, stacked: bool, height: f32) -> Div {
    let position = source.position;
    let selected = source.cycle(position as f32);
    let layers: Vec<_> = if stacked {
        (0..12).map(|i| source.cycle(i as f32 / 11.)).collect()
    } else {
        Vec::new()
    };
    let footer = match source.source_note() {
        Some(note) => caption(note.into(), format!("{:.0}%", position * 100.), theme),
        None => super::partials::view(&selected, theme),
    };
    div()
        .w_full()
        .bg(rgb(theme.scope))
        .rounded(px(crate::ui::tokens::radius::LG))
        .border_1()
        .border_color(rgb(0x000000))
        .mb_2()
        .overflow_hidden()
        .child(caption(
            source.title(),
            format!(
                "{} voice{} · {:.0}°",
                source.voices,
                if source.voices == 1 { "" } else { "s" },
                source.phase * 360.
            ),
            theme,
        ))
        .child(
            canvas(
                |_, _, _| {},
                move |at, _, window, _| {
                    super::wave_paint::table(
                        at,
                        &selected,
                        &layers,
                        position as f32,
                        theme,
                        window,
                    );
                },
            )
            .w_full()
            .h(px(height)),
        )
        .child(footer)
}

pub fn sub(values: &[f64], theme: Theme) -> Div {
    let wave = (values[0] as usize).min(5);
    let level = values[2] as f32;
    let samples = preview_sub_cycle(wave);
    div()
        .w_full()
        .rounded_md()
        .bg(rgb(theme.scope))
        .mb_2()
        .overflow_hidden()
        .child(caption(
            ["SINE", "TRIANGLE", "SAW", "SQUARE", "PULSE 25%", "ROUNDED"][wave].into(),
            format!("{:+.0} OCT · {:.0}%", values[1], values[2] * 100.),
            theme,
        ))
        .child(
            canvas(
                |_, _, _| {},
                move |at, _, window, _| {
                    grid(at, theme, window);
                    let points: Vec<_> = samples
                        .iter()
                        .enumerate()
                        .map(|(i, v)| (0.025 + i as f32 / 256. * 0.95, 0.5 - v * level * 0.4))
                        .collect();
                    crate::plugin::plot::graph::paint::area(
                        at,
                        &points,
                        0.5,
                        alpha(theme.accent, 0.13),
                        window,
                    );
                    crate::plugin::plot::visuals::beam(
                        at,
                        points.into_iter(),
                        theme.accent,
                        1.9,
                        window,
                    );
                },
            )
            .w_full()
            .h(px(108.)),
        )
}
