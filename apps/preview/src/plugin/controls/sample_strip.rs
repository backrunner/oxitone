//! The clickable source strip keeps the slot's existing picker and drop target.
//! The trace comes from prepared audio, before the instrument or insert processes it.
use crate::{
    app::preview::alpha,
    playlist::sample_waveform::SampleWaveform,
    plugin::{appearance::Device, panel::window::PluginWindow},
    ui::theme::Theme,
};
use gpui::{prelude::*, *};
use std::{path::Path, sync::Arc};

pub(super) fn binding<'a>(this: &'a PluginWindow, key: &str) -> Option<&'a str> {
    let details = this.details.as_ref()?;
    if key == "state.sampleId" {
        details.state.as_ref()?.get("sampleId")?.as_str()
    } else {
        details
            .resources
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, id)| id.as_str())
    }
}

pub(super) fn content(this: &PluginWindow, key: &str) -> (bool, Div) {
    let slot = if key == "state.sampleId" {
        "sample"
    } else {
        key
    };
    let Some(id) = binding(this, key) else {
        return (
            false,
            div().child(format!("↓ Assign or drop audio · {slot}")),
        );
    };
    let name = this
        .project
        .snapshot
        .samples
        .iter()
        .find(|s| s.id == id)
        .and_then(|s| Path::new(&s.asset_uri).file_name())
        .and_then(|n| n.to_str())
        .unwrap_or(id);

    let waveform = this.project.sample_waveforms.get(id).filter(|w| {
        this.device != Device::External
            && !w.peaks.is_empty()
            && this.details.as_ref().is_some_and(|d| {
                matches!(
                    d.info.descriptor.plugin_id.as_str(),
                    "oxitone.sampler" | "oxitone.slicer" | "oxitone.convolver"
                )
            })
    });
    let Some(waveform) = waveform else {
        return (
            false,
            div().truncate().child(format!("{slot}: {name} · Choose")),
        );
    };
    let slices = this
        .details
        .as_ref()
        .and_then(|d| d.state.as_ref())
        .and_then(|s| s.get("slices")?.get("grid")?.as_u64())
        .filter(|n| (2..=64).contains(n));
    let t = this.panel_theme();
    let seconds = waveform.frames as f64 / f64::from(waveform.sample_rate.max(1));
    let title = div()
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(rgb(t.text))
                .child(name.to_owned()),
        )
        .child(div().flex_shrink_0().child(format!("{seconds:.3} s")))
        .child(
            div()
                .flex_shrink_0()
                .text_color(rgb(t.accent))
                .child("Choose…"),
        );
    if this.plots.iter().any(|p| p.waveform.is_some()) {
        return (true, title);
    }
    let trace = div()
        .flex()
        .flex_col()
        .gap_1()
        .w_full()
        .child(title)
        .child(envelope(waveform.clone(), slices, t, this.small_panel()));
    (true, trace)
}

fn envelope(
    wave: Arc<SampleWaveform>,
    grid: Option<u64>,
    t: Theme,
    compact: bool,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |area, _, window, _| {
            let width = f32::from(area.size.width);
            if width < 2. {
                return;
            }
            let peaks = wave.overview(width as usize);
            if peaks.is_empty() {
                return;
            }
            let x0 = area.origin.x;
            let y0 = area.center().y;
            let half = area.size.height * 0.48;
            let dx = area.size.width / peaks.len() as f32;
            window.paint_quad(fill(area, rgb(t.scope)).corner_radii(px(3.)));
            window.paint_quad(fill(
                Bounds::new(point(x0, y0), size(area.size.width, px(1.))),
                alpha(t.faint, 0.5),
            ));
            for (i, (low, high)) in peaks.iter().enumerate() {
                let x = x0 + dx * i as f32;
                let slice = i * grid.unwrap_or(1) as usize / peaks.len();
                let color = if slice.is_multiple_of(2) {
                    t.accent
                } else {
                    t.secondary
                };
                let bar = Bounds::new(
                    point(x, y0 - half * *high),
                    size(dx, (half * (high - low)).max(px(1.))),
                );
                window.paint_quad(fill(bar, alpha(color, 0.85)));
            }
            // Only a uniform source grid has known positions without reading the DSP slice table.
            if let Some(n) = grid {
                for i in 1..n {
                    let frame = i * wave.frames as u64 / n;
                    let x = x0 + area.size.width * (frame as f32 / wave.frames.max(1) as f32);
                    let line = Bounds::new(point(x, area.origin.y), size(px(1.), area.size.height));
                    window.paint_quad(fill(line, alpha(t.text, 0.62)));
                }
            }
        },
    )
    .w_full()
    .h(px(if compact { 30. } else { 40. }))
}
