//! The curve, numbered handles and fine controls all use the authored knot
//! values. A loop has a closing segment back to point one, a one-shot ends
//! on the last point. Their horizontal spacing must follow the DSP.
use super::{
    graph::{
        handle::{self, Axis, Handle},
        paint,
    },
    visuals::{caption, grid, trace},
};
use crate::plugin::{
    controls::parameter_drag::Range, layout::synth::visibility, panel::window::PluginWindow,
};
use gpui::{prelude::*, *};

fn handles(id: &str, points: &[f32], once: bool, color: usize) -> Vec<Handle> {
    let segments = points.len().saturating_sub(usize::from(once)).max(1);
    points
        .iter()
        .enumerate()
        .map(|(i, point)| Handle {
            label: (i + 1).to_string(),
            position: (i as f32 / segments as f32, 0.5 - point * 0.5),
            x: None,
            y: Some(Axis::new(
                format!("{id}.point{}", i + 1),
                Range::linear(-1., 1.),
            )),
            auxiliary: None,
            color,
        })
        .collect()
}

pub(crate) fn view(id: &str, this: &PluginWindow, cx: &mut Context<PluginWindow>) -> Div {
    let details = this.details.as_ref().unwrap();
    let t = this.screen_theme();
    let value = |key: &str| visibility::value(details, &format!("{id}.{key}"));
    let points: Vec<_> = (1..=value("count") as usize)
        .map(|i| value(&format!("point{i}")) as f32)
        .collect();
    let once = value("mode") == 1.;
    let color = if id == "lfo3" { 2 } else { 1 };
    let ink = t.track(color);
    let handles = handles(id, &points, once, color);
    let samples = oxitone_instruments::wavetable::preview_drawn_lfo(
        &points,
        once,
        value("interpolation") == 1.,
    );
    let shape: Vec<_> = samples
        .iter()
        .enumerate()
        .map(|(i, y)| (i as f32 / (samples.len() - 1) as f32, 0.5 - y * 0.5))
        .collect();
    let beats = value("beats");
    let duration = if beats == 1. {
        "1 beat".into()
    } else {
        format!("{beats} beats")
    };
    let readout = handles
        .iter()
        .enumerate()
        .find(|(_, h)| Some(h.key().as_str()) == this.graph_selected.as_deref())
        .map(|(i, _)| format!("Point {}   {:+.3}", i + 1, points[i]))
        .unwrap_or_else(|| "Drag points vertically".into());
    let height = (this.height - this.keybed() - 365.).clamp(96., 238.);
    div()
        .w_full()
        .rounded_md()
        .bg(rgb(t.scope))
        .child(caption(
            if once { "ONE SHOT" } else { "LOOP" }.into(),
            duration,
            t,
        ))
        .child(
            div().relative().h(px(height)).w_full().child(
                div()
                    .absolute()
                    .inset(px(16.))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |at, _, w, _| {
                                grid(at, t, w);
                                paint::area(
                                    at,
                                    &shape,
                                    0.5,
                                    crate::app::preview::alpha(ink, 0.14),
                                    w,
                                );
                                trace(at, shape.iter().copied(), rgb(ink).into(), 2., w);
                            },
                        )
                        .size_full(),
                    )
                    .child(handle::overlay(&handles, this, cx)),
            ),
        )
        .child(caption("−1    /    0    /    +1".into(), readout, t))
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/plot/drawn_lfo.rs"]
mod tests;
