use crate::{
    app::preview::alpha,
    plugin::plot::visuals::{caption, grid, trace},
    ui::theme::Theme,
};
use gpui::{prelude::*, *};
use oxitone_instruments::wavetable::{preview_cycle, preview_sub_cycle};

pub fn oscillator(
    values: &[f64],
    advanced: [f64; 4],
    custom: Option<&serde_json::Value>,
    layer: Option<&serde_json::Value>,
    theme: Theme,
    stacked: bool,
) -> Div {
    let (source, target, position, phase) =
        (values[0] as usize, values[1] as usize, values[2], values[3]);
    let names = ["SINE", "SAW", "SQUARE", "TRIANGLE", "ORGAN", "GLASS"];
    let [bank, warp_mode, warp, _octave] = advanced;
    let frames = custom
        .filter(|_| bank == 0.)
        .and_then(|v| v.as_array())
        .filter(|a| !a.is_empty());
    let source_data = layer.and_then(|v| v.get("source"));
    let pcm = source_data
        .and_then(|v| v.get("pcm")?.as_array())
        .filter(|p| !p.is_empty());
    let title = if let Some(pcm) = pcm {
        let mode = match source_data.and_then(|v| v.get("mode")?.as_str()) {
            Some("extract") => "EXTRACT",
            Some("spectral") => "SPECTRAL",
            _ => "GRANULAR",
        };
        format!("{mode} · {} SAMPLES", pcm.len())
    } else if let Some(frames) = frames {
        format!("CUSTOM · {} FRAMES · SOURCE", frames.len())
    } else if bank == 0. {
        format!("{} → {}", names[source.min(5)], names[target.min(5)])
    } else {
        oxitone_instruments::wavetable::BANK_LABELS
            [(bank as usize).min(oxitone_instruments::wavetable::BANK_LABELS.len() - 1)]
        .to_ascii_uppercase()
    };
    let cycle = |blend: f32| {
        if let Some(pcm) = pcm {
            let size = pcm.len().min(512);
            let start = ((pcm.len() - size) as f32 * blend.clamp(0., 1.)) as usize;
            return (0..=256)
                .map(|k| pcm[start + k * (size - 1) / 256].as_f64().unwrap_or(0.) as f32)
                .collect();
        }
        if let Some(frames) = frames {
            return source_cycle(frames, blend, phase);
        }
        preview_cycle(
            bank as usize,
            source,
            target,
            blend,
            phase,
            warp_mode as usize,
            warp as f32,
        )
    };
    let selected = cycle(position as f32);
    let layers: Vec<_> = if stacked {
        (0..12).map(|i| cycle(i as f32 / 11.)).collect()
    } else {
        Vec::new()
    };
    div()
        .w_full()
        .rounded_md()
        .bg(rgb(theme.scope))
        .border_1()
        .border_color(alpha(theme.border, 0.5))
        .mb_2()
        .overflow_hidden()
        .child(caption(
            title,
            format!("WT {:02.0}%", position * 100.),
            theme,
        ))
        .child(
            canvas(
                |_, _, _| {},
                move |at, _, window, _| {
                    grid(at, theme, window);
                    if stacked {
                        for layer in (0..12).rev() {
                            trace(
                                at,
                                (0..=128).map(|i| {
                                    let x = i as f32 / 128.;
                                    (
                                        0.04 + x * 0.72 + layer as f32 * 0.018,
                                        0.66 - layers[layer][i * 2] * 0.22 - layer as f32 * 0.033,
                                    )
                                }),
                                alpha(theme.accent, 0.10 + layer as f32 * 0.022).into(),
                                1.,
                                window,
                            );
                        }
                    }
                    let points: Vec<_> = (0..=256)
                        .map(|i| {
                            let x = i as f32 / 256.;
                            (
                                if stacked {
                                    0.04 + x * 0.72 + position as f32 * 0.198
                                } else {
                                    0.025 + x * 0.95
                                },
                                if stacked {
                                    0.66 - selected[i] * 0.22 - position as f32 * 0.363
                                } else {
                                    0.5 - selected[i] * 0.4
                                },
                            )
                        })
                        .collect();
                    let baseline = if stacked {
                        0.66 - position as f32 * 0.363
                    } else {
                        0.5
                    };
                    crate::plugin::plot::graph::paint::area(
                        at,
                        &points,
                        baseline,
                        alpha(theme.accent, 0.16).into(),
                        window,
                    );
                    trace(
                        at,
                        points.iter().copied(),
                        alpha(theme.accent, 0.13).into(),
                        7.,
                        window,
                    );
                    trace(at, points.into_iter(), rgb(theme.accent).into(), 2., window);
                },
            )
            .w_full()
            .h(px(196.)),
        )
        .child(caption(
            if pcm.is_some() {
                "SOURCE PCM".into()
            } else if layer
                .is_some_and(|v| v.get("spectralWarp").is_some() || v.get("warp2").is_some())
            {
                "SOURCE BEFORE EXTRA WARP".into()
            } else if stacked {
                "12 TABLE SLICES".into()
            } else {
                "SINGLE CYCLE".into()
            },
            format!(
                "{} VOICE{} · PHASE {:.0}°",
                values[4] as usize,
                if values[4] == 1. { "" } else { "S" },
                phase * 360.
            ),
            theme,
        ))
}

/// Display the imported source before DC removal, mip limiting and phase warp.
fn source_cycle(frames: &[serde_json::Value], position: f32, phase: f64) -> Vec<f32> {
    let at = position.clamp(0., 1.) * (frames.len() - 1) as f32;
    let frame = at as usize;
    (0..=256)
        .map(|i| {
            let sample = |index: usize| {
                let Some(data) = frames[index].as_array().filter(|s| !s.is_empty()) else {
                    return 0.;
                };
                let offset = (phase + i as f64 / 256.).rem_euclid(1.) * data.len() as f64;
                let value = |j: usize| data[j % data.len()].as_f64().unwrap_or_default() as f32;
                let x = value(offset as usize);
                x + (value(offset as usize + 1) - x) * offset.fract() as f32
            };
            let first = sample(frame);
            first + (sample((frame + 1).min(frames.len() - 1)) - first) * at.fract()
        })
        .collect()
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
                        alpha(theme.accent, 0.13).into(),
                        window,
                    );
                    trace(at, points.into_iter(), rgb(theme.accent).into(), 2., window);
                },
            )
            .w_full()
            .h(px(108.)),
        )
}
